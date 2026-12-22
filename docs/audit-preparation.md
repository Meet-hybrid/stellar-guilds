# Audit preparation

This document collects what an independent reviewer needs to audit the
`guild-vault` contract. It is written for a reviewer who has not seen the
repository before.

The repository also has a second contract, `guild-directory`, a registry of
guild vaults. It holds no funds. It reads `get_config().admin` from a guild
vault and requires that admin's signature to register, update or remove a
listing. This audit scope covers `guild-vault` only; the directory is small and
is tested against real vault instances in `contracts/guild-directory/src/test.rs`.

## Scope

- **Contract:** `contracts/guild-vault/src/lib.rs`, `types.rs`.
- **Tests:** `contracts/guild-vault/src/test.rs` (43 named tests) and
  `contracts/guild-vault/src/props.rs` (1 randomised property over 64
  pseudo-random sequences of up to 30 calls, checking accounting invariants
  after every call).
- **Client:** `web/src/lib/economics.ts` (payout economics), `money.ts`
  (USDC amounts), `round.ts` (settlement rules), `guild.ts` and `format.ts`,
  with unit tests in `web/test/*.test.mjs`.
- **Deployment:** the wasm deployed to testnet (hash in
  `docs/testnet/*.json` and `web/src/config.ts`) is built from this repository.
- **Not in scope:** Stellar Core, the Soroban host, the USDC issuer, Freighter,
  and third-party dependencies except as they affect the contract.

Commit at the time of writing: the repository `main` branch after the commit
that added this document. Run `git log -1 --format=%H` for the exact hash.

## What the contract does

A group of 2 to 50 members agrees on a fixed contribution and round length in
ledgers. Each member posts a bond equal to one contribution when joining. Each
round, members contribute; settlement is permissionless and pays the member at
the current seat in join order. The payout is:

```
pool   = contribution * paid_count + collateral used to cover missed contributions
fee    = pool * 25 / 10_000
net    = pool - fee
paid   = net - recipient's own debt recovered - escrow held back
```

A member who has not received and misses a round is moved to the back of the
queue. Their missed contribution is covered from their escrow, then their bond,
and any uncovered part becomes debt and a claim for the short-paid recipient.
A recipient's remaining dues are held back as escrow up to `collateral_bps`.
After the final round, members withdraw their remaining bond and escrow, after
any outstanding debt is settled from it.

## Files to read

| File | Why |
|---|---|
| `contracts/guild-vault/src/lib.rs` | All entrypoints, accounting helpers, storage helpers. 849 lines. |
| `contracts/guild-vault/src/types.rs` | Constants, storage keys, data types, error codes. |
| `contracts/guild-vault/src/test.rs` | Scenario tests, authorization tests, boundary tests, invariant checks. |
| `contracts/guild-vault/src/props.rs` | Randomised sequence test with invariants 1-3 and token conservation. |
| `README.md` | Public description, fee model, trust assumptions, limitations. |
| `docs/threat-model.md` | Assets, actors, threats, mitigations, residual risks. |
| `SECURITY.md` | Security posture and disclosure process. |
| `scripts/testnet-demo.sh` | Reproducible testnet scenarios. |
| `docs/testnet/*.json` | Recorded testnet transactions and wasm hash. |

## Invariants

These are asserted in `test.rs` and after every call in `props.rs`:

1. `token.balance(contract) == VaultBalance + TreasuryBalance + CollateralBalance`.
2. `CollateralBalance == sum(bond + escrow)` over all members in `MemberList`.
3. `sum(debt) == sum(shortfall)` over all members.
4. `TreasuryBalance == sum(fees) - sum(withdrawals)`, never negative.
5. A member is the round recipient at most once per cycle.
6. USDC leaves only to a round recipient, a member's own collateral refund, a
   short-paid member's claim, or the treasury.
7. `paid_count <= member_count <= 50`.
8. A failed token transfer leaves no state change, because the invocation
   reverts.

## Build and test

```bash
rustup target add wasm32v1-none
cargo test --all
cargo clippy --all-targets -- -D warnings
cargo fmt --all -- --check
cd web && npm ci --ignore-scripts && npm test && npm run build
node --experimental-strip-types --test scripts/keeper/settle-due.test.ts
```

The pure payout rules live in `web/src/lib/economics.ts`, `web/src/lib/money.ts`
and `web/src/lib/round.ts`. All are tested by `web/test/*.test.mjs`. The keeper in `scripts/keeper/settle-due.ts`
uses the same `round.ts` settlement rules, so it cannot settle before the contract
allows it; `scripts/keeper/settle-due.test.ts` checks its argument parsing, CLI JSON
parsing and state decisions.

Wasm build (requires `stellar-cli` 28.x, pinned in CI):

```bash
stellar contract build
sha256sum target/wasm32v1-none/release/guild_vault.wasm
```

The deployed hash is recorded in `docs/testnet/full-cycle-2026-11-27T00-24-16Z.json`
and `web/src/config.ts`: `9b15e61351a4269a9f6a43940c7da6885385dd18f52738f43bd05ba5dde01777`.
The CI job `Build and test` rebuilds the contract on every push and enforces the
60 KiB size budget. A local rebuild can have a different hash by a few bytes
because the artifact embeds build paths; compare behaviour and exported
functions (16) rather than the local hash. CI checks that the evidence files and
`web/src/config.ts` agree on the deployed hash.

## Known limitations to discuss with the auditor

1. Below 100% collateral, a walk-away can leave members short. Debt and claims
   are recorded, but collection depends on the defaulter calling `repay_debt`
   or having a future payout.
2. Joining requires one contribution of capital for the bond.
3. `reputation_score` is informational; no function reads it.
4. `MAX_MEMBERS = 50` is a hard cap because settlement iterates all members.
5. The contract is immutable; a bug needs redeployment and migration.
6. Only no-fee, non-rebasing SEP-41 tokens are supported.
7. `MathOverflow` has no triggering test because the token contract rejects an
   overflowing transfer first; it is kept as defence in depth.
8. Checked coverage is 99.08% of lines on `lib.rs`; the uncovered lines are
   listed in the README.

## Questions for the auditor

- Can a member avoid debt by leaving, or by arranging to receive before others
  can react?
- Can the seat rotation be manipulated by `handle_default` or `leave_guild` at
  a boundary ledger?
- Are the escrow and bond balances always sufficient to cover every early
  recipient's remaining dues at 100% collateral?
- Can `pay_creditors` be re-entered or looped to pay more than the recorded
  debt?
- Is the `member` / `recipient` distinction correct when the recipient is also
  a debtor or a creditor?
- Can rounding in `fee` or `dues` leave dust that breaks invariant 1?
- Is storage TTL extension sufficient for a guild whose rounds span up to 60
  days?

## Deployment parameters used in the recorded testnet run

| Parameter | Value |
|---|---|
| Network | Stellar Testnet |
| Contribution | 100 USDC (test asset issued by the script) |
| Round length | 120 ledgers |
| Grace period | 50 ledgers |
| Seats | 2, 3 and 4 across the three scenarios |
| Collateral | 100% (10,000 bps) in the recorded full-cycle and walk-away runs |
| Fee | 0.25% (25 bps) |
| Wasm size | about 24 KB, under the 60 KiB budget |

## Disclosure

Report security issues as described in `SECURITY.md`. Do not open a public
issue for a vulnerability.
