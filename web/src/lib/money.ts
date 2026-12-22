// Pure USDC amount formatting. Kept separate from config so Node tests can
// import it without Vite's import.meta.env or the Stellar SDK.

export const USDC_DECIMALS = 7
const UNIT = 10n ** BigInt(USDC_DECIMALS)

/** Stroops to a USDC string with at most 2–7 decimals, no trailing zeros past 2. */
export function usdc(stroops: bigint | number): string {
  const v = BigInt(stroops)
  const neg = v < 0n
  const abs = neg ? -v : v
  const whole = abs / UNIT
  let frac = (abs % UNIT).toString().padStart(USDC_DECIMALS, '0').replace(/0+$/, '')
  if (frac.length < 2) frac = frac.padEnd(2, '0')
  return `${neg ? '−' : ''}${whole.toLocaleString('en-US')}.${frac}`
}

/** A decimal USDC string to stroops. Returns null for invalid input. */
export function toStroops(value: string): bigint | null {
  const m = value.trim().match(/^(\d+)(?:\.(\d{0,7}))?$/)
  if (!m) return null
  return BigInt(m[1]) * UNIT + BigInt((m[2] ?? '').padEnd(USDC_DECIMALS, '0'))
}
