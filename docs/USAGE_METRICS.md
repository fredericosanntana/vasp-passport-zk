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
| 01:17 (8 Dec) | First `ctg deploy --network testnet`: both contracts deployed (verifier 01:17:12, gate 01:17:20), post-deploy wiring failed on the read hook |
| 01:17 to 01:19 | `ctg wire` passing after the read-hook escape fix, then `ctg smoke` (4 reads) |
| 01:19 | `scripts/demo.sh` on testnet: honest proof cleared by the gate |
| 01:20 | Final `ctg doctor --network testnet`: status ready |

**Time to first `ctg deploy`: 1 hour 50 minutes** from `ctg zk init` (23:27 to
01:17). About 12 minutes of that was getting from scaffold to tested
contracts. The rest was not Caatinga: writing docs, and moving to a machine
that can reach testnet, since the development container could not.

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
| `ctg deploy --network testnet` | Both contracts in graph order, constructor args interpolated |
| `ctg wire` | Re-run the post-deploy hooks after the first run's hook failure |
| `ctg smoke` | 4 read checks against the deployed contracts |
| `ctg zk invoke main --embed-vk` | Verify a proof on the deployed verifier |
| `ctg invoke travel_gate.clear_transfer` | The gate calls, accepted and rejected |
| `ctg read travel_gate.clearance` | What the chain stores about an intent |

The deploy machine was a second environment: Stellar CLI 26.0.0 and
rustc 1.95.0 (both recorded by `ctg doctor` and in `caatinga.artifacts.json`),
same Caatinga 3.14.1. Development used the versions in the table above. A
cold `npm test` there took 2 minutes 28 seconds.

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

## Fees

Not measured. Caatinga 3.14.1 does not print the fee or the resources consumed
by `ctg deploy`, `ctg zk invoke` or `ctg invoke`, so the only cost figure here
is the `ctg estimate verify` one above (friction item 15). The transactions
are on testnet under the two contract ids in the README for anyone who wants
the exact numbers.
