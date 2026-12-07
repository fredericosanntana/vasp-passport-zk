# vasp-passport-zk

Minimal Caatinga ZK project.

## Workflow

```bash
npm install
npm test
npx ctg zk build main
npx ctg build verifier
npx ctg deploy verifier --source <identity>
npx ctg zk prove main
```

## Tests

Run the Rust verifier contract tests from the project root:

```bash
npm test
# or directly:
cargo test --manifest-path contracts/verifier/Cargo.toml
```

## Upgrading the verifier

`ctg deploy` passes the `--source` identity as the verifier admin. That identity can replace
the WASM in place, keeping the contract ID (for example after `ctg zk build main --embed-vk`):

```bash
npx ctg build verifier
npx ctg upgrade verifier --source <identity>
```

Replace `circuits/main.circom` with your circuit. Keep the entry point named `main`.
