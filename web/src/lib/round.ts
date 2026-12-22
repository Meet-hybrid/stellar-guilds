// Pure round timing and settlement rules. Mirrors `distribute_payout` in
// `contracts/guild-vault/src/lib.rs`. No network, wallet or environment is
// needed to use or test these functions.

export interface RoundConfig {
  total_rounds: number
  round_duration_ledgers: number
  grace_period_ledgers: number
}

export interface RoundCursor {
  index: number
  start_ledger: number
  paid_count: number
}

export type SettleState = 'due' | 'completed' | 'not-started' | 'before-deadline' | 'grace-running'

export interface SettleStatus {
  due: boolean
  state: SettleState
  reason: string
}

/** Last ledger at which a contribution is accepted for the current round. */
export function deadlineOf(config: RoundConfig, round: RoundCursor): number {
  return round.start_ledger + config.round_duration_ledgers
}

/** First ledger after which an incomplete round can be settled. */
export function graceEndOf(config: RoundConfig, round: RoundCursor): number {
  return deadlineOf(config, round) + config.grace_period_ledgers
}

export function settleStatus(config: RoundConfig, round: RoundCursor, ledger: number): SettleStatus {
  if (round.index >= config.total_rounds) {
    return { due: false, state: 'completed', reason: 'The cycle is complete.' }
  }
  if (round.start_ledger === 0) {
    return { due: false, state: 'not-started', reason: 'The guild has not started yet.' }
  }
  if (ledger < deadlineOf(config, round)) {
    return { due: false, state: 'before-deadline', reason: 'The round deadline has not been reached yet.' }
  }
  const allPaid = round.paid_count === config.total_rounds
  if (!allPaid && ledger <= graceEndOf(config, round)) {
    return {
      due: false,
      state: 'grace-running',
      reason: 'Some members have not paid and the grace period is still running.',
    }
  }
  return {
    due: true,
    state: 'due',
    reason: allPaid ? 'Every member paid; the round can settle.' : 'The grace period has ended; the round can settle.',
  }
}

export function canSettle(config: RoundConfig, round: RoundCursor, ledger: number): boolean {
  return settleStatus(config, round, ledger).due
}
