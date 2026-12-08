import { defineConfig } from "@caatinga/core";

// Root of the demo registry of licensed VASPs that scripts/make-input.mjs
// builds (five fixed demo credentials). A real deployment replaces it with the
// regulator's current root through `ctg invoke travel_gate.add_root`.
//
// The leading backslash is Caatinga's literal-string escape: without it a
// long decimal string looks like a Stellar CLI identity alias and Caatinga
// tries to resolve it to an address.
const DEMO_REGISTRY_ROOT =
  "48746382033873594955800062559342038478258423493861021873226324780158120925345";

// Travel Rule threshold, in the same unit the circuit uses for `amount`
// (demo: cents, i.e. 1,000.00).
const TRAVEL_RULE_THRESHOLD = 100000;

export default defineConfig({
  project: "vasp-passport-zk",
  defaultNetwork: "testnet",
  contracts: {
    verifier: {
      path: "./contracts/verifier",
      wasm: "./contracts/verifier/target/wasm32v1-none/release/verifier.wasm",
      // The verifier's constructor stores the account allowed to call upgrade();
      // `ctg deploy --source <identity>` fills in that identity's address.
      deployArgs: { admin: "${source.address}" }
    },
    travel_gate: {
      path: "./contracts/travel_gate",
      wasm: "./contracts/travel_gate/target/wasm32v1-none/release/travel_gate.wasm",
      // The gate calls the verifier, so the verifier deploys first and its
      // contract id is wired in from the artifacts — never copied by hand.
      dependsOn: ["verifier"],
      deployArgs: {
        admin: "${source.address}",
        verifier: "${contracts.verifier.contractId}",
        threshold: TRAVEL_RULE_THRESHOLD
      }
    }
  },
  networks: {
    testnet: {
      rpcUrl: "https://soroban-testnet.stellar.org",
      networkPassphrase: "Test SDF Network ; September 2015"
    },
    mainnet: {
      rpcUrl: "https://mainnet.sorobanrpc.com",
      networkPassphrase: "Public Global Stellar Network ; September 2015"
    }
  },
  // Runs after a full-graph `ctg deploy` (and on `ctg wire`): the regulator
  // publishes the registry root the gate accepts.
  postDeploy: [
    {
      contract: "travel_gate",
      method: "add_root",
      args: { root: `\\${DEMO_REGISTRY_ROOT}` }
    }
  ],
  // Read-only checks for `ctg smoke` / `ctg ci run`: the two contracts are
  // wired to each other and the gate is configured as intended.
  postDeployRead: [
    {
      contract: "travel_gate",
      method: "threshold",
      kind: "read",
      expect: { matcher: "equals", value: String(TRAVEL_RULE_THRESHOLD) }
    },
    {
      contract: "travel_gate",
      method: "is_root_accepted",
      kind: "read",
      // Two backslashes, not one: Caatinga 3.14.1 strips the literal escape
      // twice on read hooks (runPostDeployHooks unescapes, then readContract
      // runs alias resolution again on the already-unescaped value), so a
      // single escape fails with CAATINGA_ADDRESS_ALIAS_UNRESOLVED.
      // Invoke hooks (add_root above) unescape only once.
      args: { root: `\\\\${DEMO_REGISTRY_ROOT}` },
      expect: { matcher: "equals", value: "true" }
    },
    {
      contract: "travel_gate",
      method: "verifier",
      kind: "read",
      expect: { matcher: "reachable" }
    },
    {
      contract: "verifier",
      method: "admin",
      kind: "read",
      expect: { matcher: "reachable" }
    }
  ],
  zk: {
    circuits: {
      main: {
        path: "./circuits",
        protocol: "groth16",
        curve: "bls12381",
        verifierContract: "verifier"
      }
    }
  }
});
