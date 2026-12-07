# Caatinga friction log

Project: Private VASP Passport (ZK & Privacy track).
Caatinga 3.14.1 (`@caatinga/cli`, `@caatinga/core`, `@caatinga/zk`), Stellar CLI
28.0.0, Node 22, Linux x86-64. Starter: `ctg zk init --minimal`.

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

<!-- FRICTION-5-TESTNET -->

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

<!-- FRICTION-TESTNET -->
