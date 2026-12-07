//! Travel Rule Gate — clears a transfer intent when a licensed VASP proves,
//! in zero knowledge, that it is entitled to.
//!
//! The gate never learns which VASP is acting or how much is moving. It checks
//! the public half of the statement (registry root, threshold, freshness,
//! one-shot nullifier) and delegates the pairing check to the Groth16 verifier
//! contract that `ctg zk build --embed-vk` produced.
//!
//! Public signals of the `VaspPassport` circuit, in verifier order:
//! `[root, nullifier, amountCommitment, aboveThreshold, threshold, intentHash, asOf]`.
#![no_std]
use soroban_sdk::{
    contract, contractclient, contracterror, contractevent, contractimpl, contracttype,
    crypto::bls12_381::{
        Bls12381Fr as Fr, Bls12381G1Affine as G1Affine, Bls12381G2Affine as G2Affine,
    },
    vec, Address, Bytes, Env, Vec, U256,
};

/// A proof may be dated at most this far ahead of the ledger close time.
pub const MAX_CLOCK_SKEW_SECS: u64 = 300;
/// A proof older than this is refused: the licence check would be stale.
pub const MAX_PROOF_AGE_SECS: u64 = 3600;

/// ~30 days of ledgers at 5 s; clearances are kept at least this long.
const TTL_EXTEND_TO: u32 = 518_400;
const TTL_THRESHOLD: u32 = TTL_EXTEND_TO - 17_280;

/// BLS12-381 scalar field modulus, big-endian.
const FR_MODULUS_BE: [u8; 32] = [
    0x73, 0xed, 0xa7, 0x53, 0x29, 0x9d, 0x7d, 0x48, 0x33, 0x39, 0xd8, 0x08, 0x09, 0xa1, 0xd8, 0x05,
    0x53, 0xbd, 0xa4, 0x02, 0xff, 0xfe, 0x5b, 0xfe, 0xff, 0xff, 0xff, 0xff, 0x00, 0x00, 0x00, 0x01,
];

#[contracterror]
#[derive(Copy, Clone, Debug, Eq, PartialEq, PartialOrd, Ord)]
#[repr(u32)]
pub enum GateError {
    NotInitialized = 1,
    /// The root is not (or no longer) an accepted licensed-VASP registry root.
    UnknownRoot = 2,
    /// This proof was already used: same VASP, same intent.
    NullifierUsed = 3,
    /// `as_of` is ahead of the ledger by more than `MAX_CLOCK_SKEW_SECS`.
    ProofFromFuture = 4,
    /// `as_of` is older than `MAX_PROOF_AGE_SECS`.
    ProofTooOld = 5,
    /// A public value is not a canonical field element (>= the scalar modulus).
    NonCanonicalField = 6,
    /// The Groth16 verifier rejected the proof.
    InvalidProof = 7,
    /// The counterparty already cleared this intent with a different amount
    /// commitment or tier.
    CounterpartyMismatch = 8,
}

#[contracttype]
#[derive(Clone)]
enum DataKey {
    Admin,
    Verifier,
    Threshold,
    Root(U256),
    Nullifier(U256),
    Intent(U256),
}

/// Groth16 proof, laid out exactly as the verifier contract expects it.
#[contracttype]
#[derive(Clone)]
pub struct Proof {
    pub a: G1Affine,
    pub b: G2Affine,
    pub c: G1Affine,
}

/// The public half of the statement: exactly the circuit's public signals,
/// minus the threshold, which the gate supplies from its own state.
#[contracttype]
#[derive(Clone)]
pub struct Claim {
    /// Licensed-VASP registry root the proof was made against.
    pub root: U256,
    /// Poseidon(vaspSecret, intentHash).
    pub nullifier: U256,
    /// Poseidon(amount, salt).
    pub amount_commitment: U256,
    /// The circuit's `aboveThreshold` output: 0 = below the Travel Rule
    /// threshold, 1 = at or above it.
    pub tier: u32,
    /// Hash of the transfer this clearance is for.
    pub intent_hash: U256,
    /// Unix time the licence was checked against inside the circuit.
    pub as_of: u64,
}

/// What the chain remembers about a cleared intent. No identity, no amount.
#[contracttype]
#[derive(Clone, Debug, Eq, PartialEq)]
pub struct Clearance {
    /// Poseidon(amount, salt): lets an auditor holding the off-chain Travel
    /// Rule record check it matches what was cleared.
    pub amount_commitment: U256,
    /// True when the hidden amount is at or above the Travel Rule threshold,
    /// i.e. originator/beneficiary data must be exchanged off-chain.
    pub above_threshold: bool,
    /// How many distinct licensed VASPs cleared this intent (1 or 2 in practice).
    pub clearances: u32,
    pub last_cleared_at: u64,
}

#[contractevent(topics = ["cleared"], data_format = "vec")]
pub struct Cleared {
    #[topic]
    pub intent_hash: U256,
    pub nullifier: U256,
    pub above_threshold: bool,
    pub clearances: u32,
}

#[contractevent(topics = ["root"], data_format = "vec")]
pub struct RootChanged {
    #[topic]
    pub root: U256,
    pub accepted: bool,
}

/// The slice of the Caatinga-generated verifier this contract calls.
#[contractclient(name = "VerifierClient")]
pub trait VerifierInterface {
    fn verify_proof_embedded(env: Env, proof: Proof, pub_signals: Vec<Fr>) -> bool;
}

#[contract]
pub struct TravelGate;

#[contractimpl]
impl TravelGate {
    /// `verifier` is the Groth16 verifier's contract id; Caatinga fills it in
    /// from the deploy artifacts. `threshold` is in the same unit the circuit
    /// uses for `amount`.
    pub fn __constructor(env: Env, admin: Address, verifier: Address, threshold: u64) {
        let storage = env.storage().instance();
        storage.set(&DataKey::Admin, &admin);
        storage.set(&DataKey::Verifier, &verifier);
        storage.set(&DataKey::Threshold, &threshold);
    }

    /// Accept a licensed-VASP registry root. Called by the regulator (admin)
    /// every time the registry changes; older roots stay valid until revoked,
    /// so proofs in flight do not break.
    pub fn add_root(env: Env, root: U256) -> Result<(), GateError> {
        Self::require_admin(&env)?;
        Self::require_canonical(&env, &root)?;
        let key = DataKey::Root(root.clone());
        env.storage().persistent().set(&key, &true);
        Self::bump(&env, &key);
        RootChanged {
            root,
            accepted: true,
        }
        .publish(&env);
        Ok(())
    }

    /// Stop accepting a root, e.g. after a licence in that tree was withdrawn.
    pub fn revoke_root(env: Env, root: U256) -> Result<(), GateError> {
        Self::require_admin(&env)?;
        env.storage()
            .persistent()
            .remove(&DataKey::Root(root.clone()));
        RootChanged {
            root,
            accepted: false,
        }
        .publish(&env);
        Ok(())
    }

    /// Clear one transfer intent for one (anonymous) licensed VASP.
    ///
    /// Anyone may submit: the proof, not the transaction signer, carries the
    /// authority, so a relayer can pay the fee without learning anything.
    pub fn clear_transfer(env: Env, proof: Proof, claim: Claim) -> Result<Clearance, GateError> {
        let Claim {
            root,
            nullifier,
            amount_commitment,
            tier,
            intent_hash,
            as_of,
        } = claim;
        // Any tier other than 0 or 1 cannot match a proof, so it is refused
        // before paying for a pairing check.
        if tier > 1 {
            return Err(GateError::InvalidProof);
        }
        let above_threshold = tier == 1;
        let instance = env.storage().instance();
        let verifier: Address = instance
            .get(&DataKey::Verifier)
            .ok_or(GateError::NotInitialized)?;
        let threshold: u64 = instance
            .get(&DataKey::Threshold)
            .ok_or(GateError::NotInitialized)?;
        let persistent = env.storage().persistent();

        // A value >= the modulus is the same field element as its reduction,
        // so without this check one proof would verify under many different
        // `nullifier` keys and could be replayed.
        for value in [&root, &nullifier, &amount_commitment, &intent_hash] {
            Self::require_canonical(&env, value)?;
        }

        if !persistent.has(&DataKey::Root(root.clone())) {
            return Err(GateError::UnknownRoot);
        }
        let nullifier_key = DataKey::Nullifier(nullifier.clone());
        if persistent.has(&nullifier_key) {
            return Err(GateError::NullifierUsed);
        }

        let now = env.ledger().timestamp();
        if as_of > now.saturating_add(MAX_CLOCK_SKEW_SECS) {
            return Err(GateError::ProofFromFuture);
        }
        if now.saturating_sub(as_of) > MAX_PROOF_AGE_SECS {
            return Err(GateError::ProofTooOld);
        }

        let intent_key = DataKey::Intent(intent_hash.clone());
        let previous: Option<Clearance> = persistent.get(&intent_key);
        if let Some(prev) = &previous {
            if prev.amount_commitment != amount_commitment
                || prev.above_threshold != above_threshold
            {
                return Err(GateError::CounterpartyMismatch);
            }
        }

        // The threshold is taken from contract state, never from the caller:
        // a proof made against any other threshold fails the pairing check.
        let pub_signals: Vec<Fr> = vec![
            &env,
            Fr::from_u256(root),
            Fr::from_u256(nullifier.clone()),
            Fr::from_u256(amount_commitment.clone()),
            Fr::from_u256(U256::from_u32(&env, tier)),
            Fr::from_u256(U256::from_u128(&env, threshold as u128)),
            Fr::from_u256(intent_hash.clone()),
            Fr::from_u256(U256::from_u128(&env, as_of as u128)),
        ];
        if !VerifierClient::new(&env, &verifier).verify_proof_embedded(&proof, &pub_signals) {
            return Err(GateError::InvalidProof);
        }

        let clearance = Clearance {
            amount_commitment,
            above_threshold,
            clearances: previous.map_or(1, |p| p.clearances + 1),
            last_cleared_at: now,
        };
        persistent.set(&nullifier_key, &true);
        persistent.set(&intent_key, &clearance);
        Self::bump(&env, &nullifier_key);
        Self::bump(&env, &intent_key);
        instance.extend_ttl(TTL_THRESHOLD, TTL_EXTEND_TO);

        Cleared {
            intent_hash,
            nullifier,
            above_threshold,
            clearances: clearance.clearances,
        }
        .publish(&env);
        Ok(clearance)
    }

    /// What a payment contract or anchor reads before releasing funds.
    pub fn clearance(env: Env, intent_hash: U256) -> Option<Clearance> {
        env.storage()
            .persistent()
            .get(&DataKey::Intent(intent_hash))
    }

    pub fn is_root_accepted(env: Env, root: U256) -> bool {
        env.storage().persistent().has(&DataKey::Root(root))
    }

    pub fn is_nullifier_used(env: Env, nullifier: U256) -> bool {
        env.storage()
            .persistent()
            .has(&DataKey::Nullifier(nullifier))
    }

    pub fn threshold(env: Env) -> Result<u64, GateError> {
        env.storage()
            .instance()
            .get(&DataKey::Threshold)
            .ok_or(GateError::NotInitialized)
    }

    pub fn verifier(env: Env) -> Result<Address, GateError> {
        env.storage()
            .instance()
            .get(&DataKey::Verifier)
            .ok_or(GateError::NotInitialized)
    }

    pub fn admin(env: Env) -> Result<Address, GateError> {
        env.storage()
            .instance()
            .get(&DataKey::Admin)
            .ok_or(GateError::NotInitialized)
    }

    fn require_admin(env: &Env) -> Result<(), GateError> {
        Self::admin(env.clone())?.require_auth();
        Ok(())
    }

    fn require_canonical(env: &Env, value: &U256) -> Result<(), GateError> {
        let modulus = U256::from_be_bytes(env, &Bytes::from_array(env, &FR_MODULUS_BE));
        if *value < modulus {
            Ok(())
        } else {
            Err(GateError::NonCanonicalField)
        }
    }

    fn bump(env: &Env, key: &DataKey) {
        env.storage()
            .persistent()
            .extend_ttl(key, TTL_THRESHOLD, TTL_EXTEND_TO);
    }
}

#[cfg(test)]
mod test;
