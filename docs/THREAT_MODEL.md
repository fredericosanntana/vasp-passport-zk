# Threat model

## Actors

| Actor | Trusted for | Not trusted for |
| ----- | ----------- | --------------- |
| Regulator / registry admin | Putting only licensed VASPs in the tree, with the right expiry; publishing roots | Learning which VASP clears which transfer |
| VASP (prover) | Keeping `vaspSecret` secret | Honesty about membership, licence validity, tier, or reuse of proofs |
| Counterparty VASP | Nothing | Agreeing on the amount |
| Relayer / transaction submitter | Nothing | Anything: it sees only public values |
| Chain observers | Nothing | Anything |

## What a verified proof guarantees

For an accepted `clear_transfer`, all of the following hold, assuming Groth16
soundness and the hash assumptions below:

1. **Membership.** The prover knows a `vaspSecret` and `licenseExpiry` such
   that `Poseidon(Poseidon(vaspSecret), licenseExpiry)` is a leaf of a tree
   whose root the admin has accepted and not revoked.
2. **Validity.** `asOf < licenseExpiry`, and `asOf` is within
   `[ledger time − 1 h, ledger time + 5 min]`. A VASP cannot shorten or extend
   its own expiry: it is part of the leaf.
3. **Tier.** The prover knows a 64-bit `amount` with
   `aboveThreshold = (amount >= threshold)`, where `threshold` is the value in
   the gate's storage, not one chosen by the caller.
4. **Binding.** `amountCommitment = Poseidon(amount, salt)` for that same
   amount. Whoever holds the off-chain Travel Rule record (amount and salt) can
   show an auditor it matches what was cleared.
5. **One shot.** `nullifier = Poseidon(vaspSecret, intentHash)`. One VASP can
   clear one intent once. The proof cannot be moved to another intent.
6. **Agreement.** If two VASPs clear the same intent, both committed to the
   same amount commitment and tier.

## What stays private

- Which leaf, and therefore which VASP, produced the proof.
- The amount and the salt.
- The licence expiry date.
- The transfer's parties and asset: only a hash of the intent goes on-chain.

## What it does not guarantee

**The registry is a point of trust.** The proof says "listed by whoever
controls the roots". If the admin lists an unlicensed entity, or delays
revoking one, the proof is still valid. Revocation is coarse: withdrawing one
licence means publishing a new root and revoking the old one, after which
every VASP needs a fresh Merkle path. The gate keeps old roots valid until
revoked so that proofs in flight survive a registry update, which also means a
withdrawn VASP stays usable until the old root is revoked.

**It does not prove the Travel Rule data exchange happened.** It proves the
transfer was classified and committed to. Whether originator and beneficiary
data were actually exchanged for an above-threshold transfer is an off-chain
obligation; the commitment only makes it auditable afterwards.

**It does not prove the amount cleared is the amount paid.** The gate does not
move funds. A payment contract that wants that guarantee must take the amount
and salt, recompute the commitment, and compare. That contract would then see
the amount; keeping it hidden end to end needs confidential balances, which
are out of scope.

**Anonymity is only as large as the tree.** With five demo VASPs the anonymity
set is five. Timing, fee-paying account and IP address can narrow it further.
A VASP that submits its own transaction from a known account has revealed
itself; the design allows a relayer for that reason, but does not provide one.

**Both sides of one transfer are linkable to each other,** by design: they
share the intent hash. Two different transfers by the same VASP are not
linkable through nullifiers, because the intent differs.

**The tier bit leaks one bit about the amount,** and a prover who can choose
the threshold could binary-search an amount. The gate fixes the threshold in
storage to prevent that.

**Stolen secret.** Anyone holding `vaspSecret` can clear as that VASP. The
secret is a bearer credential. Rotation means a new leaf and a new root.

**Intent hash is truncated** to 248 bits of SHA-256 so it fits the field.
Collision resistance is about 124 bits.

## Cryptographic assumptions and prototype shortcuts

**Trusted setup (prototype shortcut).** `ctg zk build` runs a single-party
development ceremony. Whoever ran it could keep the toxic waste and forge
proofs for any statement. Caatinga blocks mainnet use of such artifacts. The
proving key in this repository is public and testnet-only. Production needs a
multi-party ceremony imported with `ctg zk import-ceremony` and checked with
`ctg zk verify-ceremony`.

**Hash parameters (prototype shortcut).** The circuit uses circomlib's Poseidon
template compiled for the BLS12-381 scalar field. circomlib's round constants
and MDS matrices were generated for BN254. Reduced into another field they
still define a permutation with the right structure (x^5 is a bijection in the
BLS12-381 scalar field, since 5 does not divide r − 1), but they are not the
parameters the Poseidon authors' script produces for this field, and nobody
has analysed this exact instance. Production must regenerate constants for
BLS12-381 Fr, or switch to a hash with native host support. The off-chain
implementation in `scripts/lib/poseidon.mjs` mirrors the circuit exactly, and
every proof in the test fixtures is evidence that the two agree.

**Field aliasing (handled).** Public inputs are field elements. The gate
rejects any `root`, `nullifier`, `amount_commitment` or `intent_hash` that is
not below the scalar modulus. Without that, `nullifier + r` would verify
against the same proof under an unused storage key, and a clearance could be
replayed. `non_canonical_nullifier_cannot_replay_a_proof` covers it.

**Comparison soundness (handled).** `LessThan` and `GreaterEqThan` are only
sound for inputs known to fit their bit width. The circuit range-checks
`amount`, `threshold`, `asOf` and `licenseExpiry` to 64 bits before comparing.

**Path selectors (handled).** Each `pathIndices[i]` is constrained to 0 or 1.

**Empty leaves (handled by construction).** Empty tree slots hold 0. Proving
membership of the 0 leaf would need a preimage of 0 under Poseidon.

## Contract-level notes

- **Front-running is harmless.** Someone who copies a pending `clear_transfer`
  and submits it first produces the identical clearance for the identical
  intent. They gain nothing, and the original then fails with `NullifierUsed`.
- **Admin key.** The admin can add and revoke roots. It cannot forge a
  clearance without a proof, but it can accept a root for a tree it built
  itself, which amounts to the same thing. This is the registry trust again.
- **Verifier upgrade.** The verifier scaffold is upgradeable by its admin, who
  could replace it with a contract that returns `true`. For production the
  verifier should be deployed with the key embedded and the upgrade path
  removed, or the admin should be a multisig or governance contract.
- **State expiry.** Nullifiers and clearances live in persistent storage with
  their TTL extended to about 30 days on write. Persistent entries that run
  out of TTL are archived, not deleted, and are restored when next accessed,
  so an old nullifier keeps blocking reuse. The freshness window (1 hour) is
  far shorter than the TTL in any case.
- **Denial of service.** `clear_transfer` is permissionless and each failed
  call costs the caller a fee. Cheap checks (canonical range, root, nullifier,
  freshness) run before the pairing check.
