// Off-chain half of the Private VASP Passport: the regulator's registry tree
// and the witness a VASP feeds the circuit.
import { createHash, randomBytes } from "node:crypto";
import { poseidon, R } from "./poseidon.mjs";

export const TREE_DEPTH = 16;

/** Uniform-enough field element from 31 random bytes (always < R). */
export const randomField = () => BigInt("0x" + randomBytes(31).toString("hex"));

/** Field element from an ASCII seed — demo fixtures only, never for real secrets. */
export const fieldFromSeed = (seed) =>
  BigInt("0x" + createHash("sha256").update(seed).digest("hex").slice(0, 62));

export const idCommitment = (vaspSecret) => poseidon([vaspSecret]);
export const leafOf = (vaspSecret, licenseExpiry) =>
  poseidon([idCommitment(vaspSecret), licenseExpiry]);

/**
 * Transfer intent -> 248-bit field element. Both VASPs can recompute it from
 * the transfer they agreed on; the chain only ever sees the hash.
 */
export function intentHash({ originator, beneficiary, asset, nonce }) {
  const digest = createHash("sha256")
    .update(["dpo2u-travel-rule-intent-v1", originator, beneficiary, asset, nonce].join("|"))
    .digest("hex");
  return BigInt("0x" + digest.slice(0, 62));
}

/** Fixed-depth Merkle tree; empty slots hold 0 and are never a valid leaf. */
export class LicensedVaspTree {
  constructor(leaves = [], depth = TREE_DEPTH) {
    if (leaves.length > 2 ** depth) throw new Error("tree is full");
    this.depth = depth;
    this.zeros = [0n];
    for (let i = 0; i < depth; i++) this.zeros.push(poseidon([this.zeros[i], this.zeros[i]]));
    this.layers = [leaves.map(BigInt)];
    for (let level = 0; level < depth; level++) {
      const prev = this.layers[level];
      const next = [];
      for (let i = 0; i < prev.length; i += 2) {
        next.push(poseidon([prev[i], prev[i + 1] ?? this.zeros[level]]));
      }
      this.layers.push(next);
    }
  }

  get root() {
    return this.layers[this.depth][0] ?? this.zeros[this.depth];
  }

  /** Sibling path for the leaf at `index`; pathIndices[i] = 1 when the node is a right child. */
  proof(index) {
    if (index < 0 || index >= this.layers[0].length) throw new Error("leaf index out of range");
    const pathElements = [];
    const pathIndices = [];
    let i = index;
    for (let level = 0; level < this.depth; level++) {
      pathElements.push(this.layers[level][i ^ 1] ?? this.zeros[level]);
      pathIndices.push(i & 1);
      i >>= 1;
    }
    return { pathElements, pathIndices };
  }
}

/** The public signals the circuit will output for a witness, computed off-chain. */
export function expectedPublicSignals({ tree, vasp, amount, amountSalt, threshold, intent, asOf }) {
  return {
    root: tree.root,
    nullifier: poseidon([vasp.secret, intent]),
    amountCommitment: poseidon([amount, amountSalt]),
    aboveThreshold: amount >= threshold ? 1n : 0n,
    threshold,
    intentHash: intent,
    asOf,
  };
}

/** `circuits/input.json` contents: input signals only, as decimal strings. */
export function circuitInput({ tree, leafIndex, vasp, amount, amountSalt, threshold, intent, asOf }) {
  const { pathElements, pathIndices } = tree.proof(leafIndex);
  return {
    vaspSecret: vasp.secret.toString(),
    licenseExpiry: vasp.licenseExpiry.toString(),
    pathElements: pathElements.map(String),
    pathIndices: pathIndices.map(String),
    amount: amount.toString(),
    amountSalt: amountSalt.toString(),
    threshold: threshold.toString(),
    intentHash: intent.toString(),
    asOf: asOf.toString(),
  };
}

export { poseidon, R };
