#!/usr/bin/env bash
# End-to-end testnet walkthrough. Every on-chain step goes through Caatinga.
#
#   SOURCE=alice bash scripts/demo.sh            # use contracts already in caatinga.artifacts.json
#   SOURCE=alice DEPLOY=1 bash scripts/demo.sh   # deploy (or redeploy) first
#
# SOURCE is a funded Stellar CLI identity:
#   stellar keys generate alice --network testnet --fund
set -uo pipefail  # pipefail: must_reject reads the command status through tee
cd "$(dirname "$0")/.."
SOURCE="${SOURCE:-alice}"
NETWORK="${NETWORK:-testnet}"
NONCE="${NONCE:-demo-$(date +%s)}"

step() { printf '\n\033[1m== %s\033[0m\n' "$*"; }
must_pass() { if "$@"; then echo "  -> accepted (expected)"; else echo "  -> UNEXPECTED REJECTION"; exit 1; fi; }
# A rejection only counts when the gate itself refused with the expected
# contract error. A CLI or network failure is not a rejected proof.
must_reject() { # <contract error number> <name> <command...>
  local code="$1" name="$2" log; shift 2
  log="$(mktemp)"
  if "$@" 2>&1 | tee "$log"; then
    echo "  -> UNEXPECTED ACCEPTANCE"; rm -f "$log"; exit 1
  elif grep -q "Error(Contract, #${code})" "$log"; then
    echo "  -> rejected by the gate with ${name} (#${code}), as expected"; rm -f "$log"
  else
    echo "  -> FAILED, but not with contract error #${code}: this is not a rejected proof"; rm -f "$log"; exit 1
  fi
}

if [[ "${DEPLOY:-0}" == "1" ]]; then
  step "Build both contracts"
  npx ctg build || exit 1
  step "Deploy the graph: verifier -> travel_gate, then wire the registry root"
  npx ctg deploy --network "$NETWORK" --source "$SOURCE" ${FORCE:+--force} || exit 1
fi

step "What is deployed"
npx ctg status --network "$NETWORK"

step "Smoke: gate is wired to the verifier and accepts the registry root"
npx ctg smoke --network "$NETWORK" --source "$SOURCE" || exit 1

step "Verification budget for 7 public signals"
npx ctg estimate verify main

step "VASP #2 builds a private witness for a 2,500.00 transfer (threshold 1,000.00)"
node scripts/make-input.mjs --vasp 2 --amount 250000 --nonce "$NONCE" || exit 1

step "Prove"
npx ctg zk prove main || exit 1
node scripts/export-fixture.mjs

step "1/6 Verifier alone: valid proof accepted on-chain (ctg zk invoke)"
must_pass npx ctg zk invoke main --embed-vk --network "$NETWORK" --source "$SOURCE"

step "2/6 Gate: wrong tier claimed for the same proof"
must_reject 7 InvalidProof node scripts/clear.mjs --source "$SOURCE" --network "$NETWORK" --tamper tier

step "3/6 Gate: proof reused for a different transfer intent"
must_reject 7 InvalidProof node scripts/clear.mjs --source "$SOURCE" --network "$NETWORK" --tamper intent

step "4/6 Gate: corrupted proof"
must_reject 7 InvalidProof node scripts/clear.mjs --source "$SOURCE" --network "$NETWORK" --tamper proof

step "5/6 Gate: honest proof clears the intent"
must_pass node scripts/clear.mjs --source "$SOURCE" --network "$NETWORK"

step "6/6 Gate: the same proof a second time (nullifier already used)"
must_reject 3 NullifierUsed node scripts/clear.mjs --source "$SOURCE" --network "$NETWORK"

step "What the chain now knows about the intent: no VASP, no amount"
INTENT="$(node -e 'console.log(JSON.parse(require("fs").readFileSync("demo/call.json","utf8")).intent_hash)')"
npx ctg read travel_gate.clearance --network "$NETWORK" --source "$SOURCE" --no-resolve-aliases -- --intent_hash "$INTENT"

step "A VASP whose licence lapsed cannot even produce a proof"
cp circuits/input.json /tmp/vasp-passport-input.json
node scripts/make-input.mjs --vasp 4 --amount 250000 --nonce "$NONCE-lapsed" >/dev/null
if npx ctg zk prove main >/tmp/vasp-passport-lapsed.log 2>&1; then
  echo "  -> UNEXPECTED: proof generated"; cp /tmp/vasp-passport-input.json circuits/input.json; exit 1
else
  grep -m1 -E "Assert Failed|Error" /tmp/vasp-passport-lapsed.log || true
  echo "  -> no witness, no proof (expected)"
fi
cp /tmp/vasp-passport-input.json circuits/input.json
npx ctg zk prove main >/dev/null && node scripts/export-fixture.mjs >/dev/null

printf '\n\033[1mDemo complete: 2 accepted, 4 rejected by the deployed gate, 1 refused off-chain.\033[0m\n'
