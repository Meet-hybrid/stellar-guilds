import test from 'node:test'
import assert from 'node:assert/strict'
import { canSettle, deadlineOf, graceEndOf, settleStatus } from '../src/lib/round.ts'

const CONFIG = { total_rounds: 4, round_duration_ledgers: 120, grace_period_ledgers: 50 }
const ROUND = { index: 0, start_ledger: 1000, paid_count: 4 }

test('deadline and grace end are derived from the round start ledger', () => {
  assert.equal(deadlineOf(CONFIG, ROUND), 1120)
  assert.equal(graceEndOf(CONFIG, ROUND), 1170)
})

test('a round cannot settle before every seat has joined', () => {
  const status = settleStatus(CONFIG, { index: 0, start_ledger: 0, paid_count: 0 }, 5000)
  assert.equal(status.due, false)
  assert.equal(status.state, 'not-started')
})

test('a round cannot settle before its deadline', () => {
  const status = settleStatus(CONFIG, ROUND, 1119)
  assert.equal(status.due, false)
  assert.equal(status.state, 'before-deadline')
  assert.equal(canSettle(CONFIG, ROUND, 1120), true)
})

test('when everyone paid, settlement is allowed at the deadline', () => {
  const status = settleStatus(CONFIG, ROUND, 1120)
  assert.equal(status.due, true)
  assert.equal(status.state, 'due')
  assert.match(status.reason, /Every member paid/)
})

test('an incomplete round waits for the grace period to end', () => {
  const unpaid = { index: 0, start_ledger: 1000, paid_count: 3 }
  assert.equal(settleStatus(CONFIG, unpaid, 1120).state, 'grace-running')
  assert.equal(settleStatus(CONFIG, unpaid, 1170).state, 'grace-running')
  assert.equal(settleStatus(CONFIG, unpaid, 1171).state, 'due')
})

test('a completed cycle cannot settle again', () => {
  const status = settleStatus(CONFIG, { index: 4, start_ledger: 0, paid_count: 0 }, 99999)
  assert.equal(status.due, false)
  assert.equal(status.state, 'completed')
})

test('grace is zero when the grace period is zero', () => {
  const cfg = { ...CONFIG, grace_period_ledgers: 0 }
  const unpaid = { index: 0, start_ledger: 1000, paid_count: 3 }
  assert.equal(settleStatus(cfg, unpaid, 1120).state, 'grace-running')
  assert.equal(settleStatus(cfg, unpaid, 1121).state, 'due')
})
