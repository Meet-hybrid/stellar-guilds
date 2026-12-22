// Keeper for Stellar Guilds: checks guild contracts and settles due rounds.
//
// Dry run by default: reads on-chain state and prints whether each guild is
// due. Pass --execute and a signing --source to send `distribute_payout`.
// The rules come from the shared `settleStatus` helper in web/src/lib/round.ts.
//
// Run with Node 22+:
//   node --experimental-strip-types scripts/keeper/settle-due.ts --source <key> <guild-id...>

import { execFileSync } from 'node:child_process'
import { pathToFileURL } from 'node:url'
import { settleStatus, type RoundConfig, type RoundCursor } from '../../web/src/lib/round.ts'

export interface KeeperOptions {
  execute: boolean
  help: boolean
  source: string | null
  network: string
  rpcUrl: string
  guilds: string[]
}

export interface GuildDecision {
  id: string
  due: boolean
  state: string
  reason: string
  roundIndex: number
}

const CONTRACT_ID = /^C[A-Z2-7]{55}$/

export const USAGE = `Usage: node --experimental-strip-types scripts/keeper/settle-due.ts [options] <guild-id...>

Reads each guild and settles a round when the contract rules allow it.
Dry run is the default; nothing is sent without --execute.

Options:
  --source <key>      Stellar key alias or public key. Required; simulation
                      accepts a public key, --execute needs a signing key.
  --execute           Send distribute_payout for each due guild.
  --network <name>    Stellar network name (default: testnet).
  --rpc-url <url>     Soroban RPC URL (default: testnet RPC).
  --help              Show this message.

Environment:
  STELLAR_NETWORK, STELLAR_RPC_URL, STELLAR_ACCOUNT can supply defaults.`

export function parseArgs(argv: string[], env: Record<string, string | undefined> = process.env): KeeperOptions {
  const options: KeeperOptions = {
    execute: false,
    help: false,
    source: env.STELLAR_ACCOUNT ?? null,
    network: env.STELLAR_NETWORK ?? 'testnet',
    rpcUrl: env.STELLAR_RPC_URL ?? 'https://soroban-testnet.stellar.org',
    guilds: [],
  }
  for (let i = 0; i < argv.length; i++) {
    const arg = argv[i]
    if (arg === '--help' || arg === '-h') {
      options.help = true
    } else if (arg === '--execute') {
      options.execute = true
    } else if (arg === '--source') {
      const value = argv[++i]
      if (!value) throw new Error('--source needs a value')
      options.source = value
    } else if (arg === '--network') {
      const value = argv[++i]
      if (!value) throw new Error('--network needs a value')
      options.network = value
    } else if (arg === '--rpc-url') {
      const value = argv[++i]
      if (!value) throw new Error('--rpc-url needs a value')
      options.rpcUrl = value
    } else if (arg.startsWith('--')) {
      throw new Error(`unknown option: ${arg}`)
    } else {
      if (!CONTRACT_ID.test(arg)) throw new Error(`not a guild contract ID: ${arg}`)
      options.guilds.push(arg)
    }
  }
  if (options.help) return options
  if (!options.source) throw new Error('--source is required (or set STELLAR_ACCOUNT)')
  if (options.guilds.length === 0) throw new Error('pass at least one guild contract ID')
  return options
}

export function parseCliJson(output: string): Record<string, unknown> {
  const start = output.indexOf('{')
  const end = output.lastIndexOf('}')
  if (start === -1 || end <= start) throw new Error('stellar CLI did not return JSON')
  return JSON.parse(output.slice(start, end + 1))
}

export function parseConfig(raw: Record<string, unknown>): RoundConfig {
  return {
    total_rounds: Number(raw.total_rounds),
    round_duration_ledgers: Number(raw.round_duration_ledgers),
    grace_period_ledgers: Number(raw.grace_period_ledgers),
  }
}

export function parseRound(raw: Record<string, unknown>): RoundCursor {
  return {
    index: Number(raw.index),
    start_ledger: Number(raw.start_ledger),
    paid_count: Number(raw.paid_count),
  }
}

export interface MemberState {
  has_paid: boolean
}

export function parseMembersJson(output: string): string[] {
  const start = output.indexOf('[')
  const end = output.lastIndexOf(']')
  if (start === -1 || end <= start) throw new Error('stellar CLI did not return a member list')
  const parsed = JSON.parse(output.slice(start, end + 1))
  if (!Array.isArray(parsed)) throw new Error('stellar CLI did not return a member list')
  return parsed.map((value) => String(value))
}

export function parseMemberState(raw: Record<string, unknown>): MemberState {
  return { has_paid: raw.has_paid === true }
}

export function unpaidMembers(members: string[], paid: Record<string, boolean>): string[] {
  return members.filter((member) => paid[member] !== true)
}

export function isNotYetError(error: unknown): boolean {
  const message = error instanceof Error ? error.message : String(error)
  return /Error\(Contract, #(7|8|9|14|15)\)/.test(message) ||
    /RoundNotReady|NotAllPaid|GraceNotExpired|NotActive|\bCompleted\b/.test(message)
}

export function isBenignHandleDefaultError(error: unknown): boolean {
  const message = error instanceof Error ? error.message : String(error)
  return isNotYetError(error) ||
    /Error\(Contract, #(10|18)\)/.test(message) ||
    /AlreadyDefaulted|MemberHasPaid/.test(message)
}

export function decideGuild(
  id: string,
  config: RoundConfig,
  round: RoundCursor,
  ledger: number,
): GuildDecision {
  const status = settleStatus(config, round, ledger)
  return { id, due: status.due, state: status.state, reason: status.reason, roundIndex: round.index }
}

export function extractTxHash(output: string): string | null {
  const match = output.match(/\/tx\/([0-9a-f]{64})|[Ss]igning transaction: ([0-9a-f]{64})/)
  if (!match) return null
  return match[1] ?? match[2] ?? null
}

function stellar(args: string[]): string {
  return execFileSync('stellar', args, { encoding: 'utf8', stdio: ['ignore', 'pipe', 'pipe'] })
}

function readView(options: KeeperOptions, id: string, fn: string, extra: string[] = []): Record<string, unknown> {
  const args = [
    'contract',
    'invoke',
    '--id',
    id,
    '--source-account',
    options.source!,
    '--network',
    options.network,
    '--send=no',
    '--',
    fn,
    ...extra,
  ]
  return parseCliJson(stellar(args)) as Record<string, unknown>
}

function readMembers(options: KeeperOptions, id: string): string[] {
  const args = [
    'contract',
    'invoke',
    '--id',
    id,
    '--source-account',
    options.source!,
    '--network',
    options.network,
    '--send=no',
    '--',
    'get_members',
  ]
  return parseMembersJson(stellar(args))
}

function readMemberState(options: KeeperOptions, id: string, member: string): MemberState {
  const raw = readView(options, id, 'get_member', ['--who', member])
  return parseMemberState(raw)
}

function sendHandleDefault(options: KeeperOptions, id: string, member: string): void {
  const args = [
    'contract',
    'invoke',
    '--id',
    id,
    '--source-account',
    options.source!,
    '--network',
    options.network,
    '--',
    'handle_default',
    '--delinquent_member',
    member,
  ]
  stellar(args)
}

function sendSettlement(options: KeeperOptions, id: string): string | null {
  const args = [
    'contract',
    'invoke',
    '--id',
    id,
    '--source-account',
    options.source!,
    '--network',
    options.network,
    '--',
    'distribute_payout',
  ]
  return extractTxHash(stellar(args))
}

export async function latestLedger(rpcUrl: string): Promise<number> {
  const response = await fetch(rpcUrl, {
    method: 'POST',
    headers: { 'content-type': 'application/json' },
    body: JSON.stringify({ jsonrpc: '2.0', id: 1, method: 'getLatestLedger' }),
  })
  if (!response.ok) throw new Error(`RPC returned HTTP ${response.status}`)
  const body = (await response.json()) as { result?: { sequence?: number; ledgerSequence?: number } }
  const sequence = body.result?.sequence ?? body.result?.ledgerSequence
  if (typeof sequence !== 'number') throw new Error('RPC response has no latest ledger sequence')
  return sequence
}

export async function run(options: KeeperOptions): Promise<number> {
  if (options.help) {
    console.log(USAGE)
    return 0
  }
  let failures = 0
  let ledger: number
  try {
    ledger = await latestLedger(options.rpcUrl)
  } catch (error) {
    console.error(`Cannot read latest ledger: ${(error as Error).message}`)
    return 1
  }
  for (const id of options.guilds) {
    try {
      const config = parseConfig(readView(options, id, 'get_config'))
      const round = parseRound(readView(options, id, 'get_round'))
      const members = readMembers(options, id)
      const decision = decideGuild(id, config, round, ledger)
      const label = `${id} round ${round.index + 1}`
      if (!decision.due) {
        console.log(`${label}: waiting (${decision.state}) - ${decision.reason}`)
        continue
      }
      if (!options.execute) {
        const unpaid = members.filter((member) => {
          try {
            return !readMemberState(options, id, member).has_paid
          } catch {
            return false
          }
        })
        console.log(
          `${label}: due - ${decision.reason} (dry run; ${unpaid.length} unpaid member(s); pass --execute to send)`,
        )
        continue
      }
      for (const member of members) {
        let state: MemberState
        try {
          state = readMemberState(options, id, member)
        } catch {
          continue
        }
        if (state.has_paid) continue
        try {
          sendHandleDefault(options, id, member)
          console.log(`${label}: flagged default for ${member}`)
        } catch (error) {
          if (isBenignHandleDefaultError(error)) {
            console.log(`${label}: ${member} already handled or not yet eligible`)
            continue
          }
          throw error
        }
      }
      try {
        const tx = sendSettlement(options, id)
        console.log(`${label}: settled${tx ? ` (tx ${tx})` : ''}`)
      } catch (error) {
        if (isNotYetError(error)) {
          console.log(`${label}: not yet - ${(error as Error).message}`)
          continue
        }
        throw error
      }
    } catch (error) {
      console.error(`${id}: ${(error as Error).message}`)
      failures++
    }
  }
  return failures === 0 ? 0 : 1
}

const invokedDirectly =
  process.argv[1] !== undefined && import.meta.url === pathToFileURL(process.argv[1]).href

if (invokedDirectly) {
  try {
    const options = parseArgs(process.argv.slice(2))
    const code = await run(options)
    process.exitCode = code
  } catch (error) {
    console.error((error as Error).message)
    console.error('Run with --help for usage.')
    process.exitCode = 2
  }
}
