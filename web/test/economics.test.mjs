import test from 'node:test'
import assert from 'node:assert/strict'
import { fee, heldAt, outlook } from '../src/lib/economics.ts'

const CONTRIBUTION = 1_000_000_000n // 100 USDC in stroops

test('fee takes 25 basis points of the pool, rounding down', () => {
  // 4 x 100 USDC pool: 1 USDC fee.
  assert.equal(fee(4n * CONTRIBUTION), 10_000_000n)
  // Minimum guild, 2 x 0.1 USDC: the fee is still 5,000 stroops.
  assert.equal(fee(2_000_000n), 5_000n)
  assert.equal(fee(1n), 0n)
})

test('heldAt holds back collateral_bps of remaining dues minus the bond', () => {
  // 4 seats, 100% collateral, first recipient owes 3 more contributions.
  assert.equal(heldAt(CONTRIBUTION, 4, 10_000, 0), 2n * CONTRIBUTION)
  // Same seat at 50% collateral: 1.5 contributions in dues minus the bond.
  assert.equal(heldAt(CONTRIBUTION, 4, 5_000, 0), CONTRIBUTION / 2n)
  // The last recipient owes nothing and has nothing held.
  assert.equal(heldAt(CONTRIBUTION, 4, 10_000, 3), 0n)
})

test('heldAt never returns a negative amount when dues are below the bond', () => {
  assert.equal(heldAt(CONTRIBUTION, 2, 10_000, 1, CONTRIBUTION), 0n)
})

test('outlook shows the first seat at 100% collateral as fully backed', () => {
  const seats = outlook(CONTRIBUTION, 4, 10_000)
  assert.equal(seats.length, 4)
  assert.equal(
    seats[0].paidNow,
    4n * CONTRIBUTION - fee(4n * CONTRIBUTION) - 2n * CONTRIBUTION
  )
  assert.equal(seats[0].held, 2n * CONTRIBUTION)
  assert.equal(seats[0].dues, 3n * CONTRIBUTION)
  assert.equal(seats[0].unbacked, 0n)
})

test('outlook shows the unbacked part when collateral is zero', () => {
  const seats = outlook(CONTRIBUTION, 4, 0)
  // Bond covers one contribution; the remaining two are unbacked.
  assert.equal(seats[0].held, 0n)
  assert.equal(seats[0].unbacked, 2n * CONTRIBUTION)
  assert.equal(seats[3].unbacked, 0n)
})

test('outlook matches the README table for a 5 x 100 USDC guild at 100%', () => {
  const seats = outlook(CONTRIBUTION, 5, 10_000)
  // 5 * 100 = 500 pool, 1.25 fee, 498.75 net, 300 held => 198.75 paid now.
  assert.equal(seats[0].paidNow, 1_987_500_000n)
  assert.equal(seats[0].held, 3n * CONTRIBUTION)
  assert.equal(seats[0].unbacked, 0n)
})

test('outlook matches the README table for a 5 x 100 USDC guild at 50%', () => {
  const seats = outlook(CONTRIBUTION, 5, 5_000)
  // Same 498.75 net, 100 held => 398.75 paid now; 100 of remaining dues is unbacked.
  assert.equal(seats[0].paidNow, 3_987_500_000n)
  assert.equal(seats[0].held, CONTRIBUTION)
  assert.equal(seats[0].unbacked, 2n * CONTRIBUTION)
})

test('outlook matches the README table for a 5 x 100 USDC guild at 0%', () => {
  const seats = outlook(CONTRIBUTION, 5, 0)
  // Nothing held; 100 of dues backed by the bond, 300 unbacked and recorded as debt.
  assert.equal(seats[0].paidNow, 4_987_500_000n)
  assert.equal(seats[0].held, 0n)
  assert.equal(seats[0].unbacked, 3n * CONTRIBUTION)
})
