#!/usr/bin/env bash
# Regenerates the proofs the contract tests run against. Needed after every
# `ctg zk build`, because a dev ceremony produces new keys each time.
#
#   valid         VASP #2 clears intent "demo-1" for 250000 (above threshold)
#   counterparty  VASP #1 clears the same intent with the same amount + salt
#   mismatch      VASP #3 tries to clear the same intent claiming 50
set -euo pipefail
cd "$(dirname "$0")/.."
AS_OF="${AS_OF:-$(date +%s)}"

prove() { # name, extra make-input args...
  local name="$1"; shift
  node scripts/make-input.mjs --as-of "$AS_OF" --nonce demo-1 "$@" >/dev/null
  npx ctg zk prove main >/dev/null
  node scripts/export-fixture.mjs --fixture "$name" --out "demo/$name.call.json" >/dev/null
  echo "fixture $name ok"
}

prove counterparty --vasp 1 --amount 250000
prove mismatch --vasp 3 --amount 50
prove valid --vasp 2 --amount 250000   # last, so .artifacts holds the demo proof
