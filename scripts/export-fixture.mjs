#!/usr/bin/env node
// Turns the snarkjs proof Caatinga produced into the arguments the gate
// contract takes, using Caatinga's own serializer (@caatinga/zk).
//
//   node scripts/export-fixture.mjs            -> demo/call.json (for ctg invoke)
//   node scripts/export-fixture.mjs --fixture valid   -> also write the cargo
//        test fixture contracts/travel_gate/fixtures/valid.json
import { readFile, writeFile, mkdir } from "node:fs/promises";
import { parseArgs } from "node:util";
import { serializeProof } from "@caatinga/zk";
import { concatG1Bytes, concatG2Bytes } from "@caatinga/zk/browser";

const { values } = parseArgs({
  options: {
    circuit: { type: "string", default: "main" },
    out: { type: "string", default: "demo/call.json" },
    fixture: { type: "string" },
  },
});

const dir = `.artifacts/zk/${values.circuit}`;
const proof = JSON.parse(await readFile(`${dir}/proof.json`, "utf8"));
const [root, nullifier, amountCommitment, aboveThreshold, threshold, intentHash, asOf] = JSON.parse(
  await readFile(`${dir}/public.json`, "utf8")
);

const hex = (bytes) => Buffer.from(bytes).toString("hex");
const serialized = serializeProof(proof);

const call = {
  proof: {
    a: hex(concatG1Bytes(serialized.a)),
    b: hex(concatG2Bytes(serialized.b)),
    c: hex(concatG1Bytes(serialized.c)),
  },
  root,
  nullifier,
  amount_commitment: amountCommitment,
  tier: Number(aboveThreshold),
  intent_hash: intentHash,
  as_of: Number(asOf),
  threshold: Number(threshold),
};

await mkdir("demo", { recursive: true });
await writeFile(values.out, JSON.stringify(call, null, 2) + "\n");
console.log(`wrote ${values.out}`);

if (values.fixture) {
  const path = `contracts/travel_gate/fixtures/${values.fixture}.json`;
  await mkdir("contracts/travel_gate/fixtures", { recursive: true });
  await writeFile(path, JSON.stringify(call, null, 2) + "\n");
  console.log(`wrote ${path}`);
}
