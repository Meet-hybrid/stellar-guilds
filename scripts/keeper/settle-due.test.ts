import test from 'node:test'
import assert from 'node:assert/strict'
import { decideGuild, extractTxHash, isBenignHandleDefaultError, isNotYetError, parseArgs, parseCliJson, parseConfig, parseMemberState, parseMembersJson, parseRound, unpaidMembers } from './settle-due.ts'

const GUILD = 'CC4TAGGC2ZGU3HAZAMI57P5XLMOVXO6RGW4VSYZK4BBWWBWNGO2I6EI3'
const CONFIG = { total_rounds: 4, round_duration_ledgers: 120, grace_period_ledgers: 50 }

test('parseArgs accepts a dry-run invocation with a source and a guild ID', () => {
  const options = parseArgs(['--source', 'alice', '--network', 'testnet', GUILD], {})
  assert.equal(options.execute, false)
  assert.equal(options.source, 'alice')
  assert.equal(options.network, 'testnet')
  assert.deepEqual(options.guilds, [GUILD])
})

test('parseArgs requires --source and at least one valid contract ID', () => {
  assert.throws(() => parseArgs([GUILD], {}), /--source is required/)
  assert.throws(() => parseArgs(['--source', 'alice'], {}), /at least one guild/)
  assert.throws(() => parseArgs(['--source', 'alice', 'not-a-contract'], {}), /not a guild contract ID/)
  assert.throws(() => parseArgs(['--source', 'alice', '--bogus'], {}), /unknown option/)
})

test('parseArgs reacts to --help without needing the other arguments', () => {
  const options = parseArgs(['--help'], {})
  assert.equal(options.help, true)
})

test('parseCliJson ignores CLI log lines around the JSON result', () => {
  const out = 'ℹ️ Simulating...\n{"index":1,"start_ledger":1000,"paid_count":4}\n'
  assert.deepEqual(parseCliJson(out), { index: 1, start_ledger: 1000, paid_count: 4 })
  assert.throws(() => parseCliJson('no json here'), /did not return JSON/)
})

test('parseConfig and parseRound keep only the fields the rules need', () => {
  const config = parseConfig({ ...CONFIG, admin: 'ignored' })
  assert.deepEqual(config, CONFIG)
  const round = parseRound({ index: 2, start_ledger: 500, paid_count: 4, extra: true })
  assert.deepEqual(round, { index: 2, start_ledger: 500, paid_count: 4 })
})

test('decideGuild reports due, grace-running and completed states', () => {
  const round = { index: 0, start_ledger: 1000, paid_count: 4 }
  assert.equal(decideGuild(GUILD, CONFIG, round, 1119).due, false)
  assert.equal(decideGuild(GUILD, CONFIG, round, 1120).due, true)
  const unpaid = { ...round, paid_count: 3 }
  assert.equal(decideGuild(GUILD, CONFIG, unpaid, 1120).state, 'grace-running')
  assert.equal(decideGuild(GUILD, CONFIG, unpaid, 1171).due, true)
  assert.equal(decideGuild(GUILD, CONFIG, { index: 4, start_ledger: 0, paid_count: 0 }, 9999).state, 'completed')
})

test('extractTxHash reads the transaction hash from CLI output', () => {
  const hash = 'a'.repeat(64)
  assert.equal(extractTxHash(`Signing transaction: ${hash}`), hash)
  assert.equal(extractTxHash(`https://stellar.expert/explorer/testnet/tx/${hash}`), hash)
  assert.equal(extractTxHash('no transaction here'), null)
})

test('parseMembersJson and parseMemberState read keeper inputs', () => {
  assert.deepEqual(parseMembersJson('["CA", "CB"]'), ['CA', 'CB'])
  assert.throws(() => parseMembersJson('{"not":"a list"}'), /did not return a member list/)
  assert.deepEqual(parseMemberState({ has_paid: true }), { has_paid: true })
  assert.deepEqual(parseMemberState({ has_paid: false }), { has_paid: false })
})

test('unpaidMembers selects members that have not paid', () => {
  assert.deepEqual(unpaidMembers(['a', 'b', 'c'], { a: true, b: false }), ['b', 'c'])
})

test('keeper treats contract not-yet errors as non-failures', () => {
  assert.equal(isNotYetError(new Error('stellar: Error(Contract, #7)')), true)
  assert.equal(isNotYetError(new Error('Error(Contract, #8)')), true)
  assert.equal(isNotYetError(new Error('Error(Contract, #9)')), true)
  assert.equal(isNotYetError(new Error('boom')), false)
  assert.equal(isBenignHandleDefaultError(new Error('Error(Contract, #10)')), true)
  assert.equal(isBenignHandleDefaultError(new Error('Error(Contract, #18)')), true)
})
