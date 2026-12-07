# Usage metrics

## Versions

| Tool | Version |
| ---- | ------- |
| `@caatinga/cli`, `@caatinga/core`, `@caatinga/zk` | 3.14.1 |
| Stellar CLI | 28.0.0 |
| Node.js | 22 |
| Rust (contracts) | 1.91.1, target `wasm32v1-none` |
| `soroban-sdk` | 27.0.6 |
| circom | 2.1.9 (installed by Caatinga) |
| snarkjs | 0.7.5 (installed by Caatinga) |

Starter template: `ctg zk init vasp-passport-zk --minimal` (identity circuit
plus Groth16 verifier, no frontend).

## Timeline (7 December 2026, UTC, to the nearest minute)

| Time | Event |
| ---- | ----- |
| 23:27 | `ctg zk init --minimal` |
| 23:29 | First `ctg zk build main` started on the real circuit |
| 23:34 | Build finished (about 5 minutes, almost all of it generating the size-14 dev powers of tau, a one-time cost) |
| 23:35 | First `ctg zk prove main`; public signals matched the off-chain computation |
| 23:36 | `ctg zk build main --embed-vk` |
| 23:38 | First `ctg build verifier` |
| 23:39 | Gate contract tests passing against the real verifier WASM |
<!-- TIMELINE-TESTNET -->

## Commands used

| Command | Used for |
| ------- | -------- |
| `ctg zk init --minimal` | Scaffold |
| `ctg zk build main [--embed-vk]` | Compile circuit, dev setup, generate `vk.rs` |
| `ctg zk prove main` | Proofs for the demo and for test fixtures |
| `ctg build [verifier]` | Contract WASM |
| `ctg estimate verify main` | Budget check |
| `ctg status` | ZK drift and deploy state |
| `ctg doctor --network testnet` | Environment check, first and final run |
<!-- COMMANDS-TESTNET -->

## Commands not used, and why

| Command | Why not |
| ------- | ------- |
| `ctg init` (non-ZK templates) | Started from the ZK scaffold |
| `ctg generate`, `ctg sync-env` | No frontend; TypeScript bindings are not needed by the scripts |
| `ctg zk import-ceremony`, `ctg zk verify-ceremony` | Testnet prototype on a dev ceremony; these are the production path, described in the threat model |
| `ctg rollback`, `ctg migrate artifacts` | No redeploy history to roll back; artifacts already at schema v2 |
| `ctg regression`, `ctg ci run` | No CI pipeline in this prototype; `ctg smoke` covers the read checks |
| `ctg identity export/import` | Single local identity |
| `ctg inspect` | `ctg status` was enough |

## Circuit and contract sizes

| Item | Value |
| ---- | ----- |
| Circuit constraints | 5,206 |
| Public signals | 7 (4 outputs, 3 inputs) |
| Private inputs | 36 |
| Merkle depth | 16 (65,536 VASPs) |
| `verifier.wasm` | 8,513 bytes |
| `travel_gate.wasm` | 8,934 bytes |
| Estimated verification | 65.4M CPU instructions (16.4% of the limit), 294 KB memory |

<!-- FEES-TESTNET -->
