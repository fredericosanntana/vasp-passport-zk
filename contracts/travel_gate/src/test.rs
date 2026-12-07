extern crate std;

use serde::Deserialize;
use soroban_sdk::{
    crypto::bls12_381::{Bls12381G1Affine as G1Affine, Bls12381G2Affine as G2Affine},
    testutils::{Address as _, Ledger as _, MockAuth, MockAuthInvoke},
    Address, Bytes, Env, IntoVal, U256,
};
use std::string::String;

use crate::{
    Claim, Clearance, GateError, Proof, TravelGate, TravelGateClient, FR_MODULUS_BE,
    MAX_CLOCK_SKEW_SECS, MAX_PROOF_AGE_SECS,
};

// The real verifier, exactly as `ctg build verifier` produced it, with the
// verification key that `ctg zk build main --embed-vk` baked in. These tests
// therefore run genuine BLS12-381 pairing checks on a genuine proof.
mod verifier {
    soroban_sdk::contractimport!(file = "../verifier/target/wasm32v1-none/release/verifier.wasm");
}

/// `scripts/export-fixture.mjs --fixture` writes this from `ctg zk prove main`.
#[derive(Deserialize)]
struct Fixture {
    proof: FixtureProof,
    root: String,
    nullifier: String,
    amount_commitment: String,
    tier: u32,
    intent_hash: String,
    as_of: u64,
    threshold: u64,
}

#[derive(Deserialize)]
struct FixtureProof {
    a: String,
    b: String,
    c: String,
}

/// VASP #2 clearing intent "demo-1" for an amount above the threshold.
fn fixture() -> Fixture {
    serde_json::from_str(include_str!("../fixtures/valid.json")).unwrap()
}

/// VASP #1 — the other side of the same transfer: same intent, amount and salt.
fn counterparty_fixture() -> Fixture {
    serde_json::from_str(include_str!("../fixtures/counterparty.json")).unwrap()
}

/// VASP #3 clearing the same intent while claiming a different, small amount.
fn mismatch_fixture() -> Fixture {
    serde_json::from_str(include_str!("../fixtures/mismatch.json")).unwrap()
}

fn u256(env: &Env, decimal: &str) -> U256 {
    let mut be = [0u8; 32];
    for digit in decimal.bytes() {
        let mut carry = (digit - b'0') as u16;
        for byte in be.iter_mut().rev() {
            let v = (*byte as u16) * 10 + carry;
            *byte = v as u8;
            carry = v >> 8;
        }
        assert_eq!(carry, 0, "decimal does not fit in 256 bits");
    }
    U256::from_be_bytes(env, &Bytes::from_array(env, &be))
}

fn bytes<const N: usize>(hex_str: &str) -> [u8; N] {
    hex::decode(hex_str).unwrap().try_into().unwrap()
}

/// The call a VASP makes, with every argument individually overridable.
struct Call {
    proof: Proof,
    root: U256,
    nullifier: U256,
    amount_commitment: U256,
    tier: u32,
    intent_hash: U256,
    as_of: u64,
}

impl Call {
    fn valid(env: &Env) -> Self {
        Self::from_fixture(env, fixture())
    }

    fn from_fixture(env: &Env, f: Fixture) -> Self {
        Call {
            proof: Proof {
                a: G1Affine::from_array(env, &bytes(&f.proof.a)),
                b: G2Affine::from_array(env, &bytes(&f.proof.b)),
                c: G1Affine::from_array(env, &bytes(&f.proof.c)),
            },
            root: u256(env, &f.root),
            nullifier: u256(env, &f.nullifier),
            amount_commitment: u256(env, &f.amount_commitment),
            tier: f.tier,
            intent_hash: u256(env, &f.intent_hash),
            as_of: f.as_of,
        }
    }

    fn send(&self, gate: &TravelGateClient) -> Result<Clearance, GateError> {
        let claim = Claim {
            root: self.root.clone(),
            nullifier: self.nullifier.clone(),
            amount_commitment: self.amount_commitment.clone(),
            tier: self.tier,
            intent_hash: self.intent_hash.clone(),
            as_of: self.as_of,
        };
        match gate.try_clear_transfer(&self.proof, &claim) {
            Ok(Ok(clearance)) => Ok(clearance),
            Err(Ok(error)) => Err(error),
            other => panic!("unexpected host result: {other:?}"),
        }
    }
}

struct Setup<'a> {
    env: Env,
    gate: TravelGateClient<'a>,
    admin: Address,
}

/// Gate wired to the real verifier, ledger clock at the proof's `as_of`,
/// fixture root accepted.
fn setup<'a>() -> Setup<'a> {
    setup_with_threshold(fixture().threshold)
}

fn setup_with_threshold<'a>(threshold: u64) -> Setup<'a> {
    let env = Env::default();
    let f = fixture();
    env.ledger().set_timestamp(f.as_of + 30);

    let admin = Address::generate(&env);
    let verifier_id = env.register(verifier::WASM, (admin.clone(),));
    let gate_id = env.register(TravelGate, (admin.clone(), verifier_id, threshold));
    let gate = TravelGateClient::new(&env, &gate_id);

    let root = u256(&env, &f.root);
    env.mock_auths(&[MockAuth {
        address: &admin,
        invoke: &MockAuthInvoke {
            contract: &gate_id,
            fn_name: "add_root",
            args: (root.clone(),).into_val(&env),
            sub_invokes: &[],
        },
    }]);
    gate.add_root(&root);
    env.set_auths(&[]);

    Setup { env, gate, admin }
}

#[test]
fn valid_proof_clears_the_intent() {
    let s = setup();
    let call = Call::valid(&s.env);

    let clearance = call.send(&s.gate).unwrap();

    assert_eq!(clearance.clearances, 1);
    assert_eq!(clearance.above_threshold, call.tier == 1);
    assert_eq!(clearance.amount_commitment, call.amount_commitment);
    assert_eq!(s.gate.clearance(&call.intent_hash), Some(clearance));
    assert!(s.gate.is_nullifier_used(&call.nullifier));
}

#[test]
fn nothing_is_recorded_before_a_proof_is_accepted() {
    let s = setup();
    let call = Call::valid(&s.env);

    assert_eq!(s.gate.clearance(&call.intent_hash), None);
    assert!(!s.gate.is_nullifier_used(&call.nullifier));
}

#[test]
fn replayed_proof_is_rejected() {
    let s = setup();
    let call = Call::valid(&s.env);
    call.send(&s.gate).unwrap();

    assert_eq!(call.send(&s.gate), Err(GateError::NullifierUsed));
    assert_eq!(s.gate.clearance(&call.intent_hash).unwrap().clearances, 1);
}

#[test]
fn both_vasps_can_clear_the_same_intent() {
    let s = setup();
    let originator = Call::valid(&s.env);
    let beneficiary = Call::from_fixture(&s.env, counterparty_fixture());
    assert_eq!(originator.intent_hash, beneficiary.intent_hash);
    assert_ne!(originator.nullifier, beneficiary.nullifier);

    originator.send(&s.gate).unwrap();
    let clearance = beneficiary.send(&s.gate).unwrap();

    assert_eq!(clearance.clearances, 2);
    assert_eq!(s.gate.clearance(&originator.intent_hash), Some(clearance));
    assert_eq!(beneficiary.send(&s.gate), Err(GateError::NullifierUsed));
}

#[test]
fn counterparty_claiming_another_amount_is_rejected() {
    // A perfectly valid proof, from a licensed VASP, for the same intent —
    // but it commits to a different amount and tier than the first clearance.
    let s = setup();
    let first = Call::valid(&s.env);
    let other = Call::from_fixture(&s.env, mismatch_fixture());
    assert_eq!(first.intent_hash, other.intent_hash);
    first.send(&s.gate).unwrap();

    assert_eq!(other.send(&s.gate), Err(GateError::CounterpartyMismatch));
    assert_eq!(s.gate.clearance(&first.intent_hash).unwrap().clearances, 1);
    assert!(!s.gate.is_nullifier_used(&other.nullifier));
}

#[test]
fn below_threshold_transfer_clears_as_below() {
    let s = setup();
    let call = Call::from_fixture(&s.env, mismatch_fixture());

    let clearance = call.send(&s.gate).unwrap();

    assert!(!clearance.above_threshold);
}

#[test]
fn proof_for_another_intent_is_rejected() {
    let s = setup();
    let mut call = Call::valid(&s.env);
    call.intent_hash = call.intent_hash.add(&U256::from_u32(&s.env, 1));

    assert_eq!(call.send(&s.gate), Err(GateError::InvalidProof));
    assert_eq!(s.gate.clearance(&call.intent_hash), None);
}

#[test]
fn lying_about_the_tier_is_rejected() {
    let s = setup();
    let mut call = Call::valid(&s.env);
    call.tier = 1 - call.tier;

    assert_eq!(call.send(&s.gate), Err(GateError::InvalidProof));
}

#[test]
fn tier_outside_zero_or_one_is_rejected() {
    let s = setup();
    let mut call = Call::valid(&s.env);
    call.tier = 2;

    assert_eq!(call.send(&s.gate), Err(GateError::InvalidProof));
}

#[test]
fn swapped_amount_commitment_is_rejected() {
    let s = setup();
    let mut call = Call::valid(&s.env);
    call.amount_commitment = call.amount_commitment.add(&U256::from_u32(&s.env, 1));

    assert_eq!(call.send(&s.gate), Err(GateError::InvalidProof));
}

#[test]
fn fresh_nullifier_on_an_old_proof_is_rejected() {
    let s = setup();
    let mut call = Call::valid(&s.env);
    call.nullifier = call.nullifier.add(&U256::from_u32(&s.env, 1));

    assert_eq!(call.send(&s.gate), Err(GateError::InvalidProof));
    assert!(!s.gate.is_nullifier_used(&call.nullifier));
}

#[test]
fn tampered_proof_point_is_rejected() {
    let s = setup();
    let mut call = Call::valid(&s.env);
    // Swap A and C: both are valid curve points, the proof is not.
    core::mem::swap(&mut call.proof.a, &mut call.proof.c);

    assert_eq!(call.send(&s.gate), Err(GateError::InvalidProof));
}

#[test]
fn proof_against_another_threshold_is_rejected() {
    // The gate, not the caller, supplies the threshold public input.
    let s = setup_with_threshold(fixture().threshold + 1);
    let call = Call::valid(&s.env);

    assert_eq!(call.send(&s.gate), Err(GateError::InvalidProof));
}

#[test]
fn unknown_registry_root_is_rejected() {
    let s = setup();
    let mut call = Call::valid(&s.env);
    call.root = call.root.add(&U256::from_u32(&s.env, 1));

    assert_eq!(call.send(&s.gate), Err(GateError::UnknownRoot));
}

#[test]
fn revoked_registry_root_is_rejected() {
    let s = setup();
    let call = Call::valid(&s.env);
    s.env.mock_all_auths();
    s.gate.revoke_root(&call.root);

    assert!(!s.gate.is_root_accepted(&call.root));
    assert_eq!(call.send(&s.gate), Err(GateError::UnknownRoot));
}

#[test]
fn non_canonical_nullifier_cannot_replay_a_proof() {
    // nullifier + r is the same field element, so the pairing check alone
    // would accept it under a storage key that has never been used.
    let s = setup();
    let mut call = Call::valid(&s.env);
    call.send(&s.gate).unwrap();

    let modulus = U256::from_be_bytes(&s.env, &Bytes::from_array(&s.env, &FR_MODULUS_BE));
    call.nullifier = call.nullifier.add(&modulus);

    assert_eq!(call.send(&s.gate), Err(GateError::NonCanonicalField));
}

#[test]
fn stale_proof_is_rejected() {
    let s = setup();
    let call = Call::valid(&s.env);

    s.env
        .ledger()
        .set_timestamp(call.as_of + MAX_PROOF_AGE_SECS);
    let at_limit = Call::valid(&s.env);
    s.env
        .ledger()
        .set_timestamp(call.as_of + MAX_PROOF_AGE_SECS + 1);
    assert_eq!(call.send(&s.gate), Err(GateError::ProofTooOld));

    s.env
        .ledger()
        .set_timestamp(call.as_of + MAX_PROOF_AGE_SECS);
    assert!(at_limit.send(&s.gate).is_ok());
}

#[test]
fn post_dated_proof_is_rejected() {
    let s = setup();
    let call = Call::valid(&s.env);

    s.env
        .ledger()
        .set_timestamp(call.as_of - MAX_CLOCK_SKEW_SECS - 1);
    assert_eq!(call.send(&s.gate), Err(GateError::ProofFromFuture));

    s.env
        .ledger()
        .set_timestamp(call.as_of - MAX_CLOCK_SKEW_SECS);
    assert!(call.send(&s.gate).is_ok());
}

#[test]
fn only_the_admin_can_change_registry_roots() {
    let s = setup();
    let root = U256::from_u32(&s.env, 7);

    assert!(s.gate.try_add_root(&root).is_err());
    assert!(!s.gate.is_root_accepted(&root));

    let attacker = Address::generate(&s.env);
    s.env.mock_auths(&[MockAuth {
        address: &attacker,
        invoke: &MockAuthInvoke {
            contract: &s.gate.address,
            fn_name: "add_root",
            args: (root.clone(),).into_val(&s.env),
            sub_invokes: &[],
        },
    }]);
    assert!(s.gate.try_add_root(&root).is_err());
    assert!(!s.gate.is_root_accepted(&root));

    let fixture_root = u256(&s.env, &fixture().root);
    assert!(s.gate.try_revoke_root(&fixture_root).is_err());
    assert!(s.gate.is_root_accepted(&fixture_root));
    assert_eq!(s.gate.admin(), s.admin);
}

#[test]
fn non_canonical_root_cannot_be_registered() {
    let s = setup();
    let modulus = U256::from_be_bytes(&s.env, &Bytes::from_array(&s.env, &FR_MODULUS_BE));
    s.env.mock_all_auths();

    assert_eq!(
        s.gate.try_add_root(&modulus),
        Err(Ok(GateError::NonCanonicalField))
    );
}
