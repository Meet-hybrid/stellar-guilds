# Substantive changes since the Drips Wave rejection

This document records the work done on `Meet-hybrid/stellar-guilds` after the Drips Wave framing was removed from the repository (commit `3cb1788`, 18 October 2026) and the project was not approved. It is written for an appeal reviewer who needs to see what changed, where, and how to check it.

The repository is public: https://github.com/Meet-hybrid/stellar-guilds

## Summary

- Two Soroban contracts, not one: `guild-vault` (ROSCA with default protection) and `guild-directory` (public registry of guilds).
- A Vue 3 web app that reads contract state over RPC and signs with Freighter.
- A keeper script that settles due rounds and flags defaults.
- Property-based tests, web unit tests, a threat model, and audit preparation notes.
- Testnet deployment evidence with real transactions for three vault scenarios and one directory scenario.
- CI that builds both WASMs, runs a workspace coverage gate at 99% lines, runs web tests, and checks deployment evidence.

## Phase 1: testnet evidence and security hardening (21 October 2026)

Commit `a625554` ("feat: testnet deployment with recorded evidence; repository security hardening").

- Deployed the vault contract to Stellar testnet and drove it through three scenarios with real transactions: a full cycle, a covered default, and a walk-away.
- Each scenario wrote an evidence file under `docs/testnet/` with every transaction hash.
- Added repository security hardening (dependency review, secret scanning, branch protection notes).
- Evidence files: `docs/testnet/full-cycle-2026-10-21T09-28-12Z.json`, `default-2026-10-21T09-25-17Z.json`, `walkaway-2026-10-21T09-25-17Z.json`.

## Phase 2: default protection, v2 (27 November 2026)

PR #19 ("v2: default protection (bond, demotion, escrow), web app, testnet evidence").

- Added a bond (one contribution locked on `join_guild`), an escrow (`collateral_bps` of remaining dues held back from a recipient), and automatic demotion (a member who misses before receiving moves to the back of the queue).
- Added `handle_default` (permissionless flagging of unpaid members after grace) and `repay_debt` (pays recorded claims).
- Added a web app (`web/`) with pages for creating and viewing guilds, and a live view of what each seat earns, holds, and could leave unbacked.
- Refreshed testnet evidence for all three scenarios with the v2 WASM (November 2026 files).

## Phase 3: tests, docs, and audit preparation (15 December 2026)

PR #39 ("test: add property and web tests, review docs, and deployment evidence check").

- Added `contracts/guild-vault/src/props.rs`: 64 pseudo-random sequences of up to 30 calls, checking balance, collateral, debt/claim, and token-conservation invariants after every call. No new dependency.
- Split payout economics into `web/src/lib/economics.ts` and added 6 unit tests run with Node's built-in test runner.
- Added `docs/threat-model.md` (one section per actor, with a test name or `file:line` citation on every claim).
- Added `docs/audit-preparation.md` (scope, files to read, invariants, commands, known limitations).
- Added `scripts/check-deployment-evidence.py` and ran it in CI to check that evidence files and the web WASM hash agree.
- Updated README, CONTRIBUTING, and SECURITY; added a short repository history note about the removed Drips Wave framing.

## Phase 4: keeper and settle-due panel (22 December 2026)

PR #40 ("feat: add keeper and due-round settlement panel").

- Added `scripts/keeper/settle-due.ts`: reads `get_config` and `get_round`, applies the same settlement rules as the contract and the web app, and only calls `distribute_payout` when the rules allow it. Dry run is the default.
- Added a settle-due panel in the web app (home lists guilds due to settle; offers Settle and Settle all due when a wallet is connected).

## Phase 5: issue criteria and Why Stellar (22 December 2026)

PR #41 ("test: finish issue 23 and 30 criteria plus Why Stellar section").

- Web tests now assert every row of the README Default protection table (10000, 5000, and 0 bps for a 5 x 100 USDC guild). Total web tests: 17.
- Moved pure `usdc` and `toStroops` helpers to `web/src/lib/money.ts` with round-trip and invalid-input tests.
- Added the "Why Stellar" section near the top of the README.
- Closed issues #23 and #30.

## Phase 6: second contract, guild-directory (22 December 2026)

PR #42 ("feat: add guild-directory contract"). Merged at `baf0086`.

- Added `contracts/guild-directory`: a public registry of guild vaults with `register`, `update`, `unregister`, `get_entry`, `list(start, limit)`, and `guild_count`.
- Registration requires the guild admin's signature; the admin is read from the vault's `get_config()`. Reads are permissionless.
- 17 tests against real guild vault instances.
- Updated CI to build and size-check both WASMs; moved the coverage gate from vault-only to `--workspace --lib` at 99% lines.
- Updated README, CONTRIBUTING, threat model, and audit preparation for both contracts.
- Closed issue #7's keeper half in PR #43 and closed issue #8 (property tests already existed in `contracts/guild-vault/src/props.rs`).

## Phase 7: keeper flags defaults (22 December 2026)

PR #43 ("feat: keeper flags defaults before settling due rounds"). Merged at `896993d`. Closed issue #7.

- Keeper reads `get_config`, `get_round`, and `get_members`.
- After the grace period, flags each unpaid member with `handle_default`.
- Then calls `distribute_payout`.
- Treats `RoundNotReady`, `NotAllPaid`, `GraceNotExpired`, `NotActive`, and `Completed` as "not yet" instead of failures.
- Idempotent: a re-run after settlement reports waiting and sends nothing.
- 10 keeper tests in `scripts/keeper/settle-due.test.ts`.

## Phase 8: guild-directory testnet deployment (22 December 2026)

PR #44 ("docs: add guild-directory testnet deployment evidence"). Open, CI pending.

- Uploaded `guild_directory.wasm` (SHA-256 `cd1fd3feb6c24b17306ad79f0c7c675031141d72867f688457e2e038c7177e3a`, 6,040 bytes).
- Deployed a directory instance: `CBDRJX36SRPIOKHYJDB74GX2U35N3N6KJOPB2EOZ3YHJ4E45KM2QBAAD`.
- Deployed and initialized a demo guild vault, then registered it in the directory through its vault admin (proving permissionless registration).
- Verified `guild_count`, `list`, and `get_entry` return the registered entry.
- Evidence file: `docs/testnet/guild-directory-2026-12-22T12-57-53Z.json`.

## Security and CI fixes

- Security Audit workflow failed because `cargo deny --locked` could not update a missing or stale `Cargo.lock`. Removed `--locked` from `cargo deny` in `.github/workflows/audit.yml`; local `cargo deny` passes. Security Audit uses `cargo deny` without `--locked`.
- Coverage gate changed from vault-only to `--workspace --lib` at 99% lines.
- `Cargo.lock` stays uncommitted in PRs; CI and release builds update it automatically.

## Measurable state (current)

| Check | Command | Result |
|---|---|---|
| Unit tests | `cargo test --all` | 61 passing, 0 failing (43 vault scenario tests + 1 vault property test + 17 directory tests) |
| Web tests | `cd web && npm test` | 17 passing |
| Keeper tests | `node --test scripts/keeper/settle-due.test.ts` | 10 passing |
| Lints | `cargo clippy --all-targets -- -D warnings` | clean |
| Formatting | `cargo fmt --check` | clean |
| Coverage | `cargo llvm-cov --workspace --lib` | 99% gate; vault 99.08% lines, directory 99.32% lines |
| Wasm build | `stellar contract build` | vault 24,047 bytes (16 functions), directory 6,040 bytes (6 functions) |
| Deployment evidence | `python3 scripts/check-deployment-evidence.py` | passes (6 evidence files, wasm hash `9b15e613...1777`) |
| Repo hygiene | `bash scripts/check-repo-hygiene.sh` | passes |

## Links

- PR #42 (merged): https://github.com/Meet-hybrid/stellar-guilds/pull/42
- PR #43 (merged): https://github.com/Meet-hybrid/stellar-guilds/pull/43
- PR #44 (open): https://github.com/Meet-hybrid/stellar-guilds/pull/44
- PR #41 (merged): https://github.com/Meet-hybrid/stellar-guilds/pull/41
- PR #40 (merged): https://github.com/Meet-hybrid/stellar-guilds/pull/40
- PR #39 (merged): https://github.com/Meet-hybrid/stellar-guilds/pull/39
- PR #19 (merged): https://github.com/Meet-hybrid/stellar-guilds/pull/19
- Issue #7 (closed): https://github.com/Meet-hybrid/stellar-guilds/issues/7
- Issue #8 (closed): https://github.com/Meet-hybrid/stellar-guilds/issues/8
- Issue #23 (closed): https://github.com/Meet-hybrid/stellar-guilds/issues/23
- Issue #30 (closed): https://github.com/Meet-hybrid/stellar-guilds/issues/30

## How to reproduce

```bash
git clone https://github.com/Meet-hybrid/stellar-guilds.git
cd stellar-guilds
rustup target add wasm32v1-none
cargo test --all
make check
stellar contract build
cd web && npm install && npm test && npm run build
python3 scripts/check-deployment-evidence.py
bash scripts/check-repo-hygiene.sh
```
