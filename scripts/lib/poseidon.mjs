// Poseidon over the BLS12-381 scalar field, bit-for-bit the function the
// circuit computes.
//
// The circuit uses circomlib's Poseidon template compiled with `-p bls12381`,
// so the arithmetic is mod the BLS12-381 scalar prime while the round
// constants are circomlib's (generated for BN254). That is a different
// function from circomlibjs' `buildPoseidon()`, which is hard-wired to BN254,
// so the hash is re-implemented here with plain BigInt. See THREAT_MODEL.md
// ("Hash parameters") for what that means for security.
import { readFileSync } from "node:fs";

// circomlib's optimised constants for 1 and 2 inputs (t = 2, 3), copied from
// circomlibjs 0.1.7 `src/poseidon_constants_opt.json` (GPL-3.0, iden3).
const constants = JSON.parse(
  readFileSync(new URL("./poseidon_constants.json", import.meta.url), "utf8")
);

export const R = 0x73eda753299d7d483339d80809a1d80553bda402fffe5bfeffffffff00000001n;

const N_ROUNDS_F = 8;
const N_ROUNDS_P = [56, 57];

const mod = (a) => ((a % R) + R) % R;
const pow5 = (a) => {
  const a2 = (a * a) % R;
  return (((a2 * a2) % R) * a) % R;
};
const toField = (o) => (Array.isArray(o) ? o.map(toField) : mod(BigInt(o)));

const cache = new Map();
function params(t) {
  if (!cache.has(t)) {
    cache.set(t, {
      C: toField(constants.C[t - 2]),
      S: toField(constants.S[t - 2]),
      M: toField(constants.M[t - 2]),
      P: toField(constants.P[t - 2]),
    });
  }
  return cache.get(t);
}

const mix = (state, m) =>
  state.map((_, i) => state.reduce((acc, a, j) => (acc + m[j][i] * a) % R, 0n));

export function poseidon(inputs) {
  if (inputs.length < 1 || inputs.length > N_ROUNDS_P.length) {
    throw new Error(`poseidon: unsupported arity ${inputs.length}`);
  }
  const t = inputs.length + 1;
  const nRoundsP = N_ROUNDS_P[t - 2];
  const { C, S, M, P } = params(t);
  const half = N_ROUNDS_F / 2;

  let state = [0n, ...inputs.map((x) => mod(BigInt(x)))];
  state = state.map((a, i) => (a + C[i]) % R);

  for (let r = 0; r < half - 1; r++) {
    state = state.map(pow5);
    state = state.map((a, i) => (a + C[(r + 1) * t + i]) % R);
    state = mix(state, M);
  }
  state = state.map(pow5);
  state = state.map((a, i) => (a + C[half * t + i]) % R);
  state = mix(state, P);

  for (let r = 0; r < nRoundsP; r++) {
    state[0] = (pow5(state[0]) + C[(half + 1) * t + r]) % R;
    const base = (t * 2 - 1) * r;
    const s0 = state.reduce((acc, a, j) => (acc + S[base + j] * a) % R, 0n);
    for (let k = 1; k < t; k++) {
      state[k] = (state[k] + state[0] * S[base + t + k - 1]) % R;
    }
    state[0] = s0;
  }

  for (let r = 0; r < half - 1; r++) {
    state = state.map(pow5);
    state = state.map((a, i) => (a + C[(half + 1) * t + nRoundsP + r * t + i]) % R);
    state = mix(state, M);
  }
  state = state.map(pow5);
  state = mix(state, M);
  return state[0];
}
