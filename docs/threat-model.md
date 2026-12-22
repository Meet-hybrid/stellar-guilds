# Threat model

This document describes what the guild vault protects, who can attack it, and
which risks remain. It covers the `guild-vault` contract, the `guild-directory`
contract and the web client in `web/`. It does not cover the Stellar network,
the USDC issuer, or wallets.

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

### Guild directory

`contracts/guild-directory/src/lib.rs` holds no funds. It stores one listing
per guild (admin, name, description) and a list of guild addresses. A listing
can be created, changed or removed only with the signature of the admin that
the guild vault's `get_config()` returns. The directory reads that admin itself,
so a caller cannot claim to be another guild's admin. Limits: name 1–64 bytes,
description up to 256 bytes, page size 1–20, one listing per guild (tests
`test_register_requires_vault_admin_auth`, `test_update_requires_admin_auth`,
`test_unregister_requires_admin_auth`, `test_register_rejects_duplicate`).
Residual risk: a listing says nothing about a guild's honesty or solvency, and
the admin can change or remove it at any time. Clients must read the vault for
terms and balances.

## Actors

Each actor has a section below. Every limit cites a test name or a source line.

### Guild creator / admin

- **Capabilities:** calls `initialize` once and pays for deployment.
- **Attacks considered:** change the rules later, redirect fees, withdraw
  principal, upgrade the code, or reorder seats.
- **Limits:** no admin withdrawal path, no upgrade entrypoint, no parameter
  changes after `initialize`, and `withdraw_treasury_fees` pays only the fixed
  treasury. Payouts take no recipient argument.
- **Enforced by:** `contracts/guild-vault/src/lib.rs:172` (`initialize`),
  `lib.rs:396` (`distribute_payout`), `lib.rs:653`
  (`withdraw_treasury_fees`), `test_initialize_twice_fails`,
  `test_initialize_rejects_admin_equal_treasury`,
  `test_withdraw_unauthorized_fails`.

### Treasury

- **Capabilities:** calls `withdraw_treasury_fees` to receive accrued fees.
- **Attacks considered:** take principal or collateral, or send fees to another
  address.
- **Limits:** the destination is fixed at `initialize`; withdrawal needs the
  treasury signature and rejects an empty fee balance.
- **Enforced by:** `contracts/guild-vault/src/lib.rs:653`,
  `test_treasury_withdrawal`, `test_withdraw_twice_fails`,
  `test_withdraw_unauthorized_fails`.

### Member

- **Capabilities:** joins, leaves before the start, deposits each round, repays
  debt, and withdraws remaining collateral after the final round.
- **Attacks considered:** act for another member, deposit twice, deposit after
  the deadline, leave after obligations begin, or withdraw before completion.
- **Limits:** every member action calls `require_auth`; membership freezes when
  the first contribution starts round 0; the deposit window closes at the round
  deadline; collateral withdraws only after the cycle completes.
- **Enforced by:** `contracts/guild-vault/src/lib.rs:233` (`join_guild`),
  `lib.rs:295` (`leave_guild`), `lib.rs:334` (`deposit_contribution`),
  `lib.rs:590` (`repay_debt`), `lib.rs:613` (`withdraw_collateral`),
  `test_join_takes_bond`, `test_leave_before_start_refunds_bond`,
  `test_membership_frozen_after_start`, `test_double_deposit_prevention`,
  `test_deposit_after_deadline_fails`, `test_non_member_deposit_fails`,
  `test_withdraw_collateral_before_completion_fails`, `test_withdraw_twice_fails`.

### Recipient

- **Capabilities:** receives the pot in the round for their seat.
- **Attacks considered:** choose themselves early, get paid twice, or change
  seat order after joining.
- **Limits:** the recipient is fixed to `MemberList[round.index]`; `received` is
  set at settlement and each round increments `index`; join order is frozen.
- **Enforced by:** `contracts/guild-vault/src/lib.rs:396`,
  `test_recipient_rotates_in_join_order`, `test_completed_after_final_round`,
  `test_join_assigns_join_order`.

### Defaulter

- **Capabilities:** may stop paying before or after receiving.
- **Attacks considered:** receive early and walk away, join and never pay, or
  leave to dodge a default.
- **Limits:** the bond covers one missed contribution; escrow covers missed
  rounds after receiving up to `collateral_bps`; any uncovered part becomes
  debt and a claim; a member who misses before receiving moves to the back of
  the queue; leaving is refused after the start.
- **Enforced by:** `contracts/guild-vault/src/lib.rs:396`,
  `contracts/guild-vault/src/props.rs`,
  `test_grace_period_and_default`,
  `test_default_before_receiving_is_recovered_from_own_pot`,
  `test_full_collateral_covers_default_after_receiving`,
  `test_bond_only_default_leaves_debt_that_can_be_repaid`,
  `test_membership_frozen_after_start`.

### Any caller (settler)

- **Capabilities:** calls `distribute_payout` and `handle_default` without
  being a member or the admin.
- **Attacks considered:** settle early, choose a recipient or amount, or flag a
  paid member.
- **Limits:** both calls are permissionless by design. Settlement succeeds only
  after the deadline (and after grace when someone has not paid); the
  recipient and amounts come from stored state, not arguments; `handle_default`
  only accepts an unpaid member after grace.
- **Enforced by:** `contracts/guild-vault/src/lib.rs:396`, `lib.rs:557`
  (`handle_default`), `test_payout_is_permissionless`,
  `test_payout_before_first_deposit_fails`, `test_payout_before_deadline_fails`,
  `test_payout_requires_all_paid_inside_grace`,
  `test_handle_default_before_first_deposit_fails`,
  `test_handle_default_after_completion_fails`,
  `test_handle_default_on_paid_member_fails`,
  `test_handle_default_twice_fails`.

### Token issuer and token contract

- **Capabilities:** issues USDC and holds balances through the Stellar Asset
  Contract; can freeze or claw back balances under issuer rules.
- **Attacks considered:** fake token address, non-standard token behaviour, or
  a failed transfer that leaves partial state.
- **Limits:** `initialize` calls `decimals()` on the token, so an issuer
  account is rejected. The contract assumes a standard SEP-41 token with no
  transfer fee and no rebasing. A failed token transfer reverts the whole
  invocation, so no state changes. Issuer freeze or clawback is out of scope
  and listed as a residual risk.
- **Enforced by:** `contracts/guild-vault/src/lib.rs:172`,
  `lib.rs:334` (`deposit_contribution`), `test_initialize_rejects_account_as_token`,
  `test_deposit_without_balance_fails`,
  `test_overflow_amounts_cannot_corrupt_state`, `SECURITY.md`.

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
| Admin steals funds | Loss of pool or collateral | No admin withdrawal entrypoint; payout recipient and amount are derived from state, not arguments; `withdraw_treasury_fees` pays only the fixed treasury. | `lib.rs:396`, `lib.rs:653`, `test_withdraw_unauthorized_fails`, `test_initialize_rejects_admin_equal_treasury` |
| Recipient reorders the queue or gets paid twice | Unfair payout | Recipient is `MemberList[round.index]`; `received` is set at settlement; each round increments `index`; `repay_debt`/settlement check state. | `lib.rs:396`, `test_recipient_rotates_in_join_order`, `test_completed_after_final_round` |
| Member refuses to pay after receiving | Members left short | Bond is taken at join. Recipient's remaining dues are held as escrow up to `collateral_bps`. Missed rounds are covered from escrow, then bond. Uncovered amounts become debt and claims. | `lib.rs:396`, `props.rs`, `test_full_collateral_covers_default_after_receiving`, `test_bond_only_default_leaves_debt_that_can_be_repaid` |
| Griefing by joining and never paying | Round stalls or other members lose funds | The bond covers the missed contribution, so the recipient still gets the full pot; the defaulter moves to the back and misses reputation; once the bond is gone, any shortfall becomes debt and a claim. | `lib.rs:396`, `test_grace_period_and_default`, `test_default_before_receiving_is_recovered_from_own_pot`, `test_bond_only_default_leaves_debt_that_can_be_repaid`, `props.rs` |
| Leaving seats empty to block a start | Fundraising stalls | The first contribution requires every seat to be filled; members can leave before the start and get the bond back; no funds move while the guild is forming. | `lib.rs:295`, `lib.rs:334`, `test_deposit_requires_full_guild`, `test_leave_before_start_refunds_bond` |
| Settlement front-running | Attacker chooses recipient or timing for profit | Settlement is permissionless; recipient and amount come from stored state; early or incomplete rounds fail with `RoundNotReady`, `NotAllPaid` or `GraceNotExpired`; failed calls change no state. | `lib.rs:396`, `test_payout_is_permissionless`, `test_payout_before_deadline_fails`, `test_payout_requires_all_paid_inside_grace`, `test_recipient_rotates_in_join_order` |
| Frozen or clawed-back USDC balance | Payouts blocked or principal lost | Issuer freeze and clawback are out of scope. A failed token transfer reverts the invocation, so accounting stays consistent. | `lib.rs:334`, `test_deposit_without_balance_fails`, `test_overflow_amounts_cannot_corrupt_state`, `SECURITY.md` |
| Member leaves to dodge a default | Bond returned before obligations | `leave_guild` is refused after the first deposit or round; bond stays locked. | `lib.rs:295`, `test_membership_frozen_after_start` |
| Unauthorized member action | Theft or griefing | `require_auth` on `initialize`, `join_guild`, `leave_guild`, `deposit_contribution`, `repay_debt`, `withdraw_collateral`, and treasury withdrawal. | `lib.rs:172`, `lib.rs:233`, `lib.rs:295`, `lib.rs:334`, `lib.rs:590`, `lib.rs:613`, `lib.rs:653`, `test_non_member_deposit_fails`, `test_withdraw_unauthorized_fails` |
| Double deposit or deposit after deadline | Accounting error | `has_paid` guard, deadline check, round state reset at settlement. | `lib.rs:334`, `test_double_deposit_prevention`, `test_deposit_after_deadline_fails` |
| Arithmetic overflow | Corrupt balances | `checked_*` arithmetic, `overflow-checks = true` in release profile, `MathOverflow` error variant. | `Cargo.toml`, `types.rs`, `lib.rs:731`, `test_overflow_amounts_cannot_corrupt_state` |
| Fee rounding to zero | Lost treasury revenue | Integer fee is `pool * 25 / 10_000`; minimum guild pool still yields 5,000 stroops. | `types.rs`, `lib.rs:396`, `web/test/economics.test.mjs` |
| Malicious or fake token address | Loss of funds or broken calls | `initialize` calls `decimals()` on the token, so an issuer account fails the invocation. | `lib.rs:172`, `test_initialize_rejects_account_as_token` |
| Storage archival while idle | Contract state loss | Persistent entries are bumped on every touch with a threshold of 1,000 ledgers and extension to 518,400 ledgers (~30 days). | `lib.rs:789` (`bump_instance`), `lib.rs:824` (`store_members`), `lib.rs:832` (`load_member`) |
| Griefing with large member lists | High fee or DoS | `MAX_MEMBERS = 50` is enforced in `initialize`; settlement iterates the bounded list. | `types.rs`, `lib.rs:172`, `test_initialize_rejects_bad_bounds` |
| Collusion to short-pay a recipient | Unfair outcome | Shortfall is recorded per member and assigned to the recipient as a claim; debt equals claims and is repaid earliest-seat first. | `lib.rs:731` (`pay_creditors`), `test_bond_only_default_leaves_debt_that_can_be_repaid`, `props.rs` |
| Frontend shows wrong numbers | User makes a bad decision | Pure payout economics in `web/src/lib/economics.ts` and round rules in `web/src/lib/round.ts` mirror the contract and are unit-tested; the web client never signs transactions the user did not review in their wallet. | `web/test/economics.test.mjs`, `web/test/round.test.mjs`, `web/test/money.test.mjs` |
| Supply-chain attack in CI or dependencies | Malicious code runs | Hygiene script blocks auto-run configs, binaries and npm lifecycle hooks; GuildGuard scans PRs; `cargo audit`/`cargo deny`; pinned stellar-cli with checksum. | `scripts/check-repo-hygiene.sh`, `.github/workflows/ci.yml`, `deny.toml`, `SECURITY.md` |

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
9. **Token issuer freeze or clawback.** The USDC issuer can freeze or claw back
   balances under its own rules. The contract cannot prevent this; a blocked
   transfer reverts the call without corrupting accounting.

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

## Review status

Reviewed by maintainer Meet-hybrid on 2026-12-22 against the acceptance
criteria of issue #30. Update this line when the document is reviewed again.
