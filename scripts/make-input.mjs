#!/usr/bin/env node
// Builds the demo registry of licensed VASPs and writes circuits/input.json
// for one transfer, plus demo/claim.json with the public values the gate
// contract will be called with.
//
//   node scripts/make-input.mjs [--amount 250000] [--vasp 2] [--nonce demo-1]
//                               [--threshold 100000] [--as-of <unix>]
//
// Demo secrets are derived from fixed seeds so the walkthrough is
// reproducible. A real VASP generates `vaspSecret` locally with a CSPRNG and
// never lets it leave its own infrastructure.
import { mkdir, writeFile } from "node:fs/promises";
import { parseArgs } from "node:util";
import {
  LicensedVaspTree,
  circuitInput,
  expectedPublicSignals,
  fieldFromSeed,
  intentHash,
  leafOf,
} from "./lib/passport.mjs";

const { values } = parseArgs({
  options: {
    amount: { type: "string", default: "250000" },
    threshold: { type: "string", default: "100000" },
    vasp: { type: "string", default: "2" },
    nonce: { type: "string", default: "demo-1" },
    "as-of": { type: "string" },
    out: { type: "string", default: "circuits/input.json" },
    claim: { type: "string", default: "demo/claim.json" },
  },
});

// Licences valid until 2030-01-01, except VASP #4 whose licence lapsed in 2025.
const VALID_UNTIL = 1893456000n;
const LAPSED = 1735689600n;
const registry = ["vasp-a", "vasp-b", "vasp-c", "vasp-d", "vasp-e"].map((name, i) => ({
  name,
  secret: fieldFromSeed(`dpo2u-demo-secret:${name}`),
  licenseExpiry: i === 4 ? LAPSED : VALID_UNTIL,
}));

const tree = new LicensedVaspTree(registry.map((v) => leafOf(v.secret, v.licenseExpiry)));
const leafIndex = Number(values.vasp);
const vasp = registry[leafIndex];
if (!vasp) throw new Error(`--vasp must be 0..${registry.length - 1}`);

const amount = BigInt(values.amount);
const threshold = BigInt(values.threshold);
const asOf = BigInt(values["as-of"] ?? Math.floor(Date.now() / 1000));
const amountSalt = fieldFromSeed(`dpo2u-demo-salt:${values.nonce}`);
const intent = intentHash({
  originator: "VASP-BR-ORIGINATOR",
  beneficiary: "VASP-BR-BENEFICIARY",
  asset: "USDC",
  nonce: values.nonce,
});

const witness = { tree, leafIndex, vasp, amount, amountSalt, threshold, intent, asOf };
const expected = expectedPublicSignals(witness);

await writeFile(values.out, JSON.stringify(circuitInput(witness), null, 2) + "\n");
await mkdir("demo", { recursive: true });
await writeFile(
  values.claim,
  JSON.stringify(
    Object.fromEntries(Object.entries(expected).map(([k, v]) => [k, v.toString()])),
    null,
    2
  ) + "\n"
);

console.log(`registry root   ${expected.root}`);
console.log(`proving as      leaf #${leafIndex} (identity stays private)`);
console.log(`intent hash     ${expected.intentHash}`);
console.log(`tier            ${expected.aboveThreshold === 1n ? "AT/ABOVE" : "BELOW"} threshold ${threshold}`);
console.log(`wrote           ${values.out}, ${values.claim}`);
