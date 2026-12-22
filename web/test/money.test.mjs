import test from 'node:test'
import assert from 'node:assert/strict'
import { toStroops, usdc } from '../src/lib/money.ts'

test('usdc and toStroops round-trip whole and fractional USDC', () => {
  assert.equal(usdc(0n), '0.00')
  assert.equal(toStroops('0'), 0n)
  assert.equal(usdc(1n), '0.0000001')
  assert.equal(toStroops('0.0000001'), 1n)
  assert.equal(usdc(1_000_000_000n), '100.00')
  assert.equal(toStroops('100'), 1_000_000_000n)
  assert.equal(usdc(123_456_789n), '12.3456789')
  assert.equal(toStroops('12.3456789'), 123_456_789n)
  assert.equal(usdc(-1n), '−0.0000001')
})

test('toStroops rejects more than 7 decimals and bad input', () => {
  for (const bad of ['1.23456789', '-1', 'abc', '', '1.2.3', '.5']) {
    assert.equal(toStroops(bad), null)
  }
})
