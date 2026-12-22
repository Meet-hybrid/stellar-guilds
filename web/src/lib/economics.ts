// Pure payout economics. These formulas mirror `distribute_payout` in
// `contracts/guild-vault/src/lib.rs`. They accept bigint stroops, so no
// network, wallet or environment is needed to test them.

export const FEE_BPS = 25n
export const BPS = 10_000n

export function fee(pool: bigint): bigint {
  return (pool * FEE_BPS) / BPS
}

/** Escrow the contract holds back from the recipient of round `r`. */
export function heldAt(c: bigint, seats: number, bps: number, r: number, bond = c): bigint {
  const dues = (c * BigInt(seats - 1 - r) * BigInt(bps)) / BPS
  return dues > bond ? dues - bond : 0n
}

export interface SeatOutlook {
  round: number
  /** Transferred at payout when everyone pays. */
  paidNow: bigint
  /** Held in escrow and returned round by round. */
  held: bigint
  /** Dues still owed after receiving. */
  dues: bigint
  /** Part of those dues not backed by bond or escrow. */
  unbacked: bigint
}

/** What every seat receives, holds and could leave unbacked. */
export function outlook(c: bigint, seats: number, bps: number): SeatOutlook[] {
  const pool = c * BigInt(seats)
  const net = pool - fee(pool)
  return Array.from({ length: seats }, (_, r) => {
    const held = heldAt(c, seats, bps, r)
    const dues = c * BigInt(seats - 1 - r)
    const backed = c + held
    return { round: r, paidNow: net - held, held, dues, unbacked: dues > backed ? dues - backed : 0n }
  })
}
