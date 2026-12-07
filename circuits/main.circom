pragma circom 2.1.6;

// Private VASP Passport — Travel Rule clearance without disclosure.
//
// The prover is a VASP (exchange, anchor, custodian) about to send or receive
// a transfer. With ONE proof it shows that:
//
//   1. MEMBERSHIP  it controls a credential listed in the regulator-maintained
//                  Merkle tree of licensed VASPs (root is public, leaf is not);
//   2. VALIDITY    that licence has not expired at the public date `asOf`;
//   3. TIER        the hidden transfer amount is correctly classified as
//                  below / at-or-above the public Travel Rule threshold;
//   4. BINDING     the amount is committed (so the off-chain Travel Rule record
//                  can later be audited against it), and
//   5. ONE-SHOT    the proof is bound to one transfer intent and yields a
//                  nullifier, so it can never clear a second transfer.
//
// Nothing about WHICH VASP it is, or HOW MUCH is moving, becomes public.
//
// Public signals, in the order snarkjs / the verifier see them:
//   [0] root              (output) Merkle root of the licensed-VASP tree
//   [1] nullifier         (output) Poseidon(vaspSecret, intentHash)
//   [2] amountCommitment  (output) Poseidon(amount, amountSalt)
//   [3] aboveThreshold    (output) 1 if amount >= threshold, else 0
//   [4] threshold         (input)  Travel Rule threshold, same unit as amount
//   [5] intentHash        (input)  hash of the transfer intent (248-bit)
//   [6] asOf              (input)  unix time the licence is checked against

include "./lib/poseidon.circom";
include "./lib/comparators.circom";
include "./lib/bitify.circom";

// Hash of an ordered pair, with a selector bit that swaps the pair.
// `isRight` = 1 means the running node is the RIGHT child.
template MerkleStep() {
    signal input node;
    signal input sibling;
    signal input isRight;
    signal output parent;

    isRight * (isRight - 1) === 0;

    signal left;
    signal right;
    left <== node + isRight * (sibling - node);
    right <== sibling + isRight * (node - sibling);

    component h = Poseidon(2);
    h.inputs[0] <== left;
    h.inputs[1] <== right;
    parent <== h.out;
}

template VaspPassport(depth) {
    // ---- private witness ----
    signal input vaspSecret;            // known only to the VASP
    signal input licenseExpiry;         // unix time, fixed by the regulator in the leaf
    signal input pathElements[depth];
    signal input pathIndices[depth];
    signal input amount;                // transfer amount, 64-bit
    signal input amountSalt;            // blinding for the commitment

    // ---- public inputs ----
    signal input threshold;
    signal input intentHash;
    signal input asOf;

    // ---- public outputs ----
    signal output root;
    signal output nullifier;
    signal output amountCommitment;
    signal output aboveThreshold;

    // 1. MEMBERSHIP -------------------------------------------------------
    // idCommitment = Poseidon(vaspSecret) is what the VASP hands the regulator
    // at licensing time; the regulator inserts leaf = Poseidon(idCommitment,
    // licenseExpiry). The VASP cannot change its own expiry without changing
    // the leaf, and so the root.
    component idCommitment = Poseidon(1);
    idCommitment.inputs[0] <== vaspSecret;

    component leaf = Poseidon(2);
    leaf.inputs[0] <== idCommitment.out;
    leaf.inputs[1] <== licenseExpiry;

    component step[depth];
    signal node[depth + 1];
    node[0] <== leaf.out;
    for (var i = 0; i < depth; i++) {
        step[i] = MerkleStep();
        step[i].node <== node[i];
        step[i].sibling <== pathElements[i];
        step[i].isRight <== pathIndices[i];
        node[i + 1] <== step[i].parent;
    }
    root <== node[depth];

    // 2. VALIDITY ---------------------------------------------------------
    // Range-check both timestamps to 64 bits before comparing: LessThan is
    // only sound on inputs known to fit in its bit width.
    component expiryBits = Num2Bits(64);
    expiryBits.in <== licenseExpiry;
    component asOfBits = Num2Bits(64);
    asOfBits.in <== asOf;

    component notExpired = LessThan(64);
    notExpired.in[0] <== asOf;
    notExpired.in[1] <== licenseExpiry;
    notExpired.out === 1;

    // 3. TIER -------------------------------------------------------------
    component amountBits = Num2Bits(64);
    amountBits.in <== amount;
    component thresholdBits = Num2Bits(64);
    thresholdBits.in <== threshold;

    component tier = GreaterEqThan(64);
    tier.in[0] <== amount;
    tier.in[1] <== threshold;
    aboveThreshold <== tier.out;

    // 4. BINDING ----------------------------------------------------------
    component commitment = Poseidon(2);
    commitment.inputs[0] <== amount;
    commitment.inputs[1] <== amountSalt;
    amountCommitment <== commitment.out;

    // 5. ONE-SHOT ---------------------------------------------------------
    // Same VASP + same intent => same nullifier, whatever the amount or salt.
    component nf = Poseidon(2);
    nf.inputs[0] <== vaspSecret;
    nf.inputs[1] <== intentHash;
    nullifier <== nf.out;
}

component main {public [threshold, intentHash, asOf]} = VaspPassport(16);
