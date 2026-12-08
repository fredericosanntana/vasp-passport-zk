#!/usr/bin/env node
// Submits the current proof to the gate through Caatinga:
//
//   ctg invoke travel_gate.clear_transfer --proof '{…}' --claim '{…}'
//
// The contract id comes from caatinga.artifacts.json; nothing is pasted.
//
//   node scripts/clear.mjs --source alice                 honest call
//   node scripts/clear.mjs --source alice --tamper tier   lie about the tier
//   node scripts/clear.mjs --source alice --tamper intent reuse the proof for another transfer
//   node scripts/clear.mjs --source alice --tamper proof  corrupt the proof itself
//
// Exits 0 when the gate cleared the intent, 1 when it refused.
import { spawnSync } from "node:child_process";
import { readFile } from "node:fs/promises";
import { parseArgs } from "node:util";

const { values } = parseArgs({
  options: {
    source: { type: "string", default: process.env.CAATINGA_SOURCE ?? "alice" },
    network: { type: "string", default: "testnet" },
    call: { type: "string", default: "demo/call.json" },
    tamper: { type: "string" },
  },
});

const call = JSON.parse(await readFile(values.call, "utf8"));

switch (values.tamper) {
  case undefined:
    break;
  case "tier":
    call.tier = 1 - call.tier;
    break;
  case "intent":
    call.intent_hash = (BigInt(call.intent_hash) + 1n).toString();
    break;
  case "proof":
    // A and C are both valid G1 points, so this is a well-formed wrong proof.
    [call.proof.a, call.proof.c] = [call.proof.c, call.proof.a];
    break;
  default:
    throw new Error(`unknown --tamper "${values.tamper}" (tier | intent | proof)`);
}

const args = [
  "ctg",
  "invoke",
  "travel_gate.clear_transfer",
  "--network",
  values.network,
  "--source",
  values.source,
  // Both values are JSON, never an identity alias.
  "--no-resolve-aliases",
  // Commander (ctg) would parse --proof/--claim as its own options; "--"
  // forwards them to the contract method instead.
  "--",
  "--proof",
  JSON.stringify(call.proof),
  "--claim",
  JSON.stringify({
    root: call.root,
    nullifier: call.nullifier,
    amount_commitment: call.amount_commitment,
    tier: call.tier,
    intent_hash: call.intent_hash,
    as_of: call.as_of,
  }),
];

const result = spawnSync("npx", args, { stdio: "inherit" });
process.exit(result.status === 0 ? 0 : 1);
