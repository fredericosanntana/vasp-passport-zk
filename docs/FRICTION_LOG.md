# Caatinga friction log

Project: Private VASP Passport (ZK & Privacy track).
Caatinga 3.14.1 (`@caatinga/cli`, `@caatinga/core`, `@caatinga/zk`), Stellar CLI
28.0.0 for development and 26.0.0 on the machine that deployed to testnet,
Node 22, Linux x86-64. Starter: `ctg zk init --minimal`.

Each entry says how it was found: **observed** means it happened during the
build; **read** means it comes from reading Caatinga's source after something
looked off, and was not reproduced as a failure.

## What worked well

- **Scaffold to first proof was quick.** `ctg zk init --minimal`, then
  `ctg zk build main` and `ctg zk prove main` worked first time on a real
  circuit (5,206 constraints). Circom and snarkjs were installed for me,
  pinned and checksum-verified. I never touched a `.ptau` file.
- **`deployArgs` placeholders.** `verifier: "${contracts.verifier.contractId}"`
  plus `dependsOn` meant the gate was wired to the verifier with no contract id
  ever copied by hand. This is the feature that made a two-contract ZK app
  practical in the time available.
- **`ctg estimate verify`** answered "will 7 public signals fit in a
  transaction" before anything was deployed (65.4M of 400M instructions).
- **`--embed-vk`** generating `vk.rs` removed a whole class of mistakes:
  the gate calls `verify_proof_embedded` and never handles a verification key.
- **`@caatinga/zk` exports its serializers.** `serializeProof` let me produce
  the gate's arguments and the Rust test fixtures with Caatinga's own byte
  layout instead of re-deriving it.
- **The docs are honest about scope.** `docs/zk.md` says plainly that BN254,
  Noir and zkVMs are out, and why. That saved me from designing for BN254.

## Friction

### 1. No hash story for BLS12-381 (high, observed)

Caatinga compiles with `-p bls12381` only. Almost every real circuit needs a
hash, and the one everybody reaches for, circomlib's Poseidon, ships constants
generated for BN254. It compiles and runs under `-p bls12381`, silently, as a
different function with unreviewed parameters. `circomlibjs` cannot compute it
off-chain at all, because it is hard-wired to BN254.

This cost more time than anything else: I had to work out that the optimised
constant tables are still self-consistent in another field, then write a
BigInt Poseidon (`scripts/lib/poseidon.mjs`) and confirm it against the
circuit's own outputs.

*Suggestion:* a section in `docs/zk.md` on hashing under BLS12-381, and ideally
a `@caatinga/zk` helper (or a vetted circuit in the `zk-starter` template) with
parameters generated for the BLS12-381 scalar field. A Merkle membership
example in the template would cover what most ZK submissions need.

### 2. `ctg zk build` gives circom no include path (medium, observed)

`include "circomlib/circuits/poseidon.circom";` fails, because `circom` is run
without `-l node_modules`. I vendored the seven circomlib files I needed into
`circuits/lib/`.

*Suggestion:* pass `-l <project>/node_modules` by default, or add an
`includePaths` field to `zk.circuits.<name>`.

### 3. Includes in subfolders are not part of the circuit hash (medium, read)

`hashCircuitSources` hashes the `.circom` files directly inside the circuit
directory and does not recurse. With the vendoring that item 2 forces, the
files in `circuits/lib/` are outside the hash, so the ceremony drift check
would not notice a change to the Poseidon implementation.

*Suggestion:* hash the include closure, or at least recurse.

### 4. `--embed-vk` always runs a new ceremony (medium, observed)

`ctg zk build main --embed-vk` re-ran the dev trusted setup, so the keys
changed and every proof made so far stopped verifying. The docs do say so.
What is missing is a way to emit `vk.rs` from the key I already have. Deciding
to embed the key late meant redoing proofs and fixtures.

*Suggestion:* `ctg zk embed-vk <circuit>`, or `--reuse-keys`.

### 5. Numeric string arguments look like identity aliases (medium, read)

`looksLikeStellarAlias` treats any `[A-Za-z0-9_-]{3,}` string as a possible
Stellar CLI identity. A `U256` passed as a decimal string, or just `100000`,
matches. In `postDeploy` hooks I escape the registry root with a leading
backslash, and `scripts/clear.mjs` passes `--no-resolve-aliases`. I did not
find this in the docs until I read `resolve-method-args.ts`.

*Suggestion:* never treat an all-digit string as an alias; better, resolve
aliases only for parameters whose spec type is `Address`.

*Confirmed on testnet.* `ctg read travel_gate.is_root_accepted -- --root <decimal>`
fails with `CAATINGA_ADDRESS_ALIAS_UNRESOLVED` ("got identity alias
"4874...5345""). Output in `docs/evidence/wire.txt`, case 2.

### 6. No scaffolded test for my own circuit (medium, observed)

The verifier scaffold's `test()` checks a hard-coded multiplier proof with a
hard-coded key. It keeps passing whatever circuit I write, so it says nothing
about my circuit. To get a real proof into `cargo test` I wrote
`scripts/export-fixture.mjs` and a decimal-to-`U256` helper.

*Suggestion:* `ctg zk export-fixture <circuit>` writing proof, public signals
and (optionally) VK in the byte layout the verifier takes, plus a scaffolded
test that reads it.

### 7. `ctg zk invoke` only reaches the verifier (low, observed)

That is the right default, but real applications put a contract in front of
the verifier. For the gate I had to serialise the proof myself and go through
`ctg invoke`. The helpers exist, but `concatG1Bytes` / `concatG2Bytes` are only
exported from `@caatinga/zk/browser`, which is an odd place to look from a
Node script.

*Suggestion:* export the concat helpers from the package root, and document
"calling your own contract with a proof" in the ZK tutorial.

### 8. `ctg doctor` says "ready" when it could not reach the network (low, observed)

On the first run the machine had no route to the RPC. Doctor printed
`testnet: protocol unknown (fetch failed)` and still ended with
`Status: ready`. It also reported `rustc 1.97.0` as fine while both contracts
declare `rust-version = "1.91.1"`. See `docs/evidence/doctor-first-run.txt`.

*Suggestion:* downgrade the status to "ready (network unchecked)", and compare
`rustc` against the contracts' `rust-version`.

### 9. Progress bars flood non-interactive output (low, observed)

The circom download printed its progress bar several hundred times on one line
when stdout was not a terminal. In CI logs that buries the real output.

*Suggestion:* print progress only when `process.stdout.isTTY`.

### 10. No guidance on which ZK artifacts to commit (low, observed)

The scaffold's `.gitignore` excludes `.artifacts/` entirely. A clone can then
not prove against an already-deployed verifier, since a rebuild makes new
keys. I committed the proving key, verification key, r1cs and witness
generator by hand-editing `.gitignore`.

*Suggestion:* a short "reproducible proving" note, or a `ctg zk pack` that
lists what a third party needs.

### 11. Scaffold npm scripts cover the verifier only (low, observed)

After adding a second contract, `npm run build` and `npm run deploy` in the
scaffolded `package.json` still built and deployed only `verifier`. Easy to
fix, easy to miss.

## Found during the testnet run (8 December 2026)

### 12. Read hooks strip the alias escape twice (high, confirmed on testnet)

The same escaped value, `\\<decimal root>` in TypeScript source (one
backslash at run time), worked in the `postDeploy` invoke hook and failed in
the `postDeployRead` hook with `CAATINGA_ADDRESS_ALIAS_UNRESOLVED`.
`runPostDeployHooks` removes the escape, then `readContract` runs alias
resolution again on the already-unescaped value. The effect on the first
deploy: both contracts deployed, then "Deploy succeeded, but post-deploy
wiring failed" (`docs/evidence/deploy.txt`), and `ctg wire` failed the same
way until the read hook's argument carried two backslashes
(`docs/evidence/wire.txt`, cases 1 and 3).

The error's hint says to escape with a leading backslash, which is what the
config already did, so the hint sends you in a circle.

*Suggestion:* unescape once, in one place; or skip alias resolution for
hook arguments that were already resolved.

### 13. `ctg invoke` and `ctg read` need `--` before method arguments (medium, confirmed on testnet)

`ctg invoke travel_gate.clear_transfer --proof ... --claim ...` is rejected by
the CLI's own option parser as unknown options. The method arguments have to
follow a bare `--`. I had read the examples as allowing both forms.

*Suggestion:* say it in the `--help` text of both commands, and make the
unknown-option error suggest `--`.

### 14. A CLI error looks the same as a contract rejection (medium, my mistake, worth a guard)

This one is mine, but the tool made it easy. The demo script had a helper that
treated any non-zero exit as "the gate rejected the proof". On the first
testnet run, steps 2 to 4 "passed" because of item 13: the CLI refused the
arguments and the contract was never called. Both cases exit with
`CAATINGA_INVOKE_FAILED`-style output and status 1.

The script now requires the exact contract error, `Error(Contract, #7)` or
`#3`, in the output, and fails on anything else.

*Suggestion:* distinct exit codes for "CLI or argument error", "simulation
failed with a contract error" and "transaction failed", and a
`--expect-error <code>` flag on `ctg invoke`, which would make negative smoke
tests a one-liner.

### 15. No fee or resource figures after a real call (low, observed)

`ctg estimate verify` gives a fitted estimate before deploy. After
`ctg deploy`, `ctg zk invoke` and `ctg invoke`, nothing reports what the real
transactions cost, so the metrics file can only quote the estimate.

*Suggestion:* print fee charged and CPU instructions used, or add
`ctg estimate --from-tx <hash>`.

### 16. One `ctg build` failed and then passed unchanged (low, observed once)

On the deploy machine one `ctg build` failed and the same command passed on
the next attempt with no change. I could not reproduce it and count it as
environmental, but the error did not say which underlying step failed.
