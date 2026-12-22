# Threat model

This document describes what the guild vault protects, who can attack it, and
which risks remain. It covers the `guild-vault` contract and the web client in
`web/`. It does not cover the Stellar network, the USDC issuer, or wallets.

## System in one paragraph

A guild has a fixed number of seats, a fixed contribution in USDC, a fixed
round length in ledgers, a treasury address, and a collateral setting
(`collateral_bps`). Members join by posting one contribution as a bond. Each
round, every member contributes. Settlement is permissionless and pays the
member at the current seat in join order, minus a 0.25% fee to the treasury and
minus collateral held back for that member's remaining dues. A member who
misses a round is covered first from their own escrow, then their bond; any
remaining amount becomes their debt and a claim for members who were
short-paid. The contract is immutable: there is no admin withdrawal, no upgrade
entrypoint, and no way to change the schedule after `initialize`.

## Assets

1. **Round contributions** held in `VaultBalance` until settlement.
2. **Member collateral** held in `CollateralBalance`: every bond plus every
   escrow.
3. **Treasury fees** accrued in `TreasuryBalance` until the treasury withdraws
   them.
4. **The payout order** itself: each member's right to receive one pot in seat
   order.
5. **Reputation records** written on chain (informational only).

## Actors

| Actor | Powers | Limits |
|---|---|---|
| Guild creator / admin | Calls `initialize` once and pays for deployment. | No withdrawal path, no upgrade path, no parameter changes after `initialize`, no control over payout order. |
| Treasury | Calls `withdraw_treasury_fees` to receive accrued fees. | Can only send fees to the fixed treasury address. Cannot touch principal or collateral. |
| Member | Joins, leaves before start, deposits, repays debt, withdraws collateral after completion. | Can only move their own funds; auth is required on every member action. |
| Recipient | Receives the pot in their round. | No special entrypoint; settlement chooses the recipient from `MemberList`. |
| Any caller | Triggers `distribute_payout` and `handle_default`. | Permissionless by design. Can only advance state along the rules; cannot choose amounts or recipients. |
| Token contract | Holds and transfers USDC via the Stellar Asset Contract. | Trusted to behave as a standard SEP-41 token. |

## Trust assumptions

1. **USDC behaves as a standard Stellar Asset Contract**: no transfer fees, no
   rebasing, 7 decimals, transfers either succeed or fail atomically.
2. **Soroban host and Stellar consensus** execute the contract correctly and do
   not reorder or censor transactions for profit.
3. **Ledger sequence numbers** advance at roughly 5 seconds per ledger. Round
   timing is approximate in wall-clock time.
4. **The treasury key is held responsibly.** If it is lost, fees are
   unrecoverable. This is deliberate: there is no fee-redirection function.
5. **The wasm hash deployed is the one built from this repository.**
   `scripts/testnet-demo.sh` records the hash in each evidence file; CI checks
   that the evidence and the web configuration agree.

## Threats and mitigations

| Threat | Impact | Mitigation | Where |
|---|---|---|---|
| Admin steals funds | Loss of pool or collateral | No admin withdrawal entrypoint; payout recipient and amount are derived from state, not arguments; `withdraw_treasury_fees` pays only the fixed treasury. | `lib.rs` `distribute_payout`, `withdraw_treasury_fees`, `test.rs` trust tests |
| Recipient reorders the queue or gets paid twice | Unfair payout | Recipient is `MemberList[round.index]`; `received` is set at settlement; each round increments `index`; `repay_debt`/settlement check state. | `lib.rs`, `test_recipient_rotates_in_join_order`, `test_completed_after_final_round` |
| Member refuses to pay after receiving | Members left short | Bond is taken at join. Recipient's remaining dues are held as escrow up to `collateral_bps`. Missed rounds are covered from escrow, then bond. Uncovered amounts become debt and claims. | `lib.rs` settlement loop, `props.rs`, `test_walkaway_*` |
| Member leaves to dodge a default | Bond returned before obligations | `leave_guild` is refused after the first deposit or round; bond stays locked. | `lib.rs` `leave_guild`, `test_membership_frozen_after_start` |
| Unauthorized member action | Theft or griefing | `require_auth` on `initialize`, `join_guild`, `leave_guild`, `deposit_contribution`, `repay_debt`, `withdraw_collateral`, and treasury withdrawal. | `lib.rs`, auth tests in `test.rs` |
| Double deposit or deposit after deadline | Accounting error | `has_paid` guard, deadline check, round state reset at settlement. | `lib.rs`, `test_double_deposit_prevention`, `test_deposit_after_deadline_fails` |
| Arithmetic overflow | Corrupt balances | `checked_*` arithmetic, `overflow-checks = true` in release profile, `MathOverflow` error variant. | `Cargo.toml`, `lib.rs` helpers, `test_overflow_amounts_cannot_corrupt_state` |
| Fee rounding to zero | Lost treasury revenue | Integer fee is `pool * 25 / 10_000`; minimum guild pool still yields 5,000 stroops. | `types.rs`, README fee table, tests |
| Malicious or fake token address | Loss of funds or broken calls | `initialize` calls `decimals()` on the token, so an issuer account fails the invocation. | `lib.rs` `initialize`, `test_initialize_rejects_account_as_token` |
| Storage archival while idle | Contract state loss | Persistent entries are bumped on every touch with a threshold of 1,000 ledgers and extension to 518,400 ledgers (~30 days). | `lib.rs` `bump_instance`, `load_member`, `store_members` |
| Griefing with large member lists | High fee or DoS | `MAX_MEMBERS = 50` is enforced in `initialize`; settlement iterates the bounded list. | `types.rs`, `lib.rs` `initialize` |
| Collusion to short-pay a recipient | Unfair outcome | Shortfall is recorded per member and assigned to the recipient as a claim; debt equals claims and is repaid earliest-seat first. | `lib.rs` `pay_creditors`, invariant tests |
| Frontend shows wrong numbers | User makes a bad decision | Pure payout economics in `web/src/lib/economics.ts` mirror the contract and are unit-tested; the web client never signs transactions the user did not review in their wallet. | `web/test/economics.test.mjs` |
| Supply-chain attack in CI or dependencies | Malicious code runs | Hygiene script blocks auto-run configs, binaries and npm lifecycle hooks; GuildGuard scans PRs; `cargo audit`/`cargo deny`; pinned stellar-cli with checksum. | `scripts/`, `.github/workflows/`, `SECURITY.md` |

## Residual risks

These are accepted and documented in the README and `SECURITY.md`:

1. **Unbacked walk-away.** If `collateral_bps < 10_000`, a member who receives
   early and stops paying can leave a shortfall. The contract records debt and
   claims, but nothing forces repayment.
2. **Debt collection is voluntary.** `repay_debt` is the only path to clear
   debt before the debtor's own payout. A debtor who never pays keeps the debt
   on chain and their reputation record shows the missed rounds.
3. **No audit.** The contract has unit and property tests but has not been
   independently audited.
4. **Immutable contract.** A bug requires redeployment and migration. There is
   no emergency stop or admin override by design.
5. **USDC-only assumptions.** Tokens with transfer fees or rebasing are out of
   scope.
6. **Ledger time.** Round deadlines use ledger sequence numbers, not wall-clock
   time, and depend on network close times.
7. **Wallet and browser security.** The web app depends on Freighter and the
   user's device; a compromised browser or extension is outside this model.
8. **Social recovery of keys.** Lost member or treasury keys cannot be
   recovered by the contract.

## Out of scope

- Stellar Core, Soroban host, and consensus bugs.
- USDC issuer freeze, blacklist, or upgrade behaviour.
- KYC, sanctions screening, and legal compliance of guild creators or members.
- Fiat on-ramps and SEP-24 anchors (not integrated).

## Review checklist

- Does a change add a new way for a non-owner to move tokens?
- Does a change add a state update before a token transfer that can fail?
- Does a new error path leave balances unchanged?
- Do invariants 1-3 still hold after each new entrypoint? Run
  `cargo test props::`.
