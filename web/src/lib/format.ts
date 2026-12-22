import { NETWORK, SECONDS_PER_LEDGER } from '../config'
import { toStroops, usdc } from './money'

export { toStroops, usdc }

/** Ledger count to a rough human duration. */
export function duration(ledgers: number): string {
  const s = Math.max(0, ledgers) * SECONDS_PER_LEDGER
  if (s < 90) return `${s}s`
  const m = Math.round(s / 60)
  if (m < 90) return `${m} min`
  const h = Math.round(m / 6) / 10
  if (h < 48) return `${h} h`
  return `${Math.round(h / 24)} days`
}

export function short(address: string): string {
  return `${address.slice(0, 4)}…${address.slice(-4)}`
}

export const explorer = {
  account: (a: string) => `${NETWORK.explorer}/${a.startsWith('C') ? 'contract' : 'account'}/${a}`,
  tx: (h: string) => `${NETWORK.explorer}/tx/${h}`,
}
