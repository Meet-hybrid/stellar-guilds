//! Randomised property tests for the guild vault.
//!
//! The unit tests in `test.rs` cover named scenarios. This test drives the
//! contract through 64 pseudo-random sequences of joins, exits, payments,
//! settlements, defaults, debt repayments and withdrawals, and checks the
//! accounting invariants after every call. Errors are allowed: a rejected call
//! must still leave the invariants intact.

use crate::{GuildParams, GuildVaultContract, GuildVaultContractClient};
use soroban_sdk::testutils::{Address as _, Ledger as _};
use soroban_sdk::{token, Address, Env, Vec};

/// Plenty for any random sequence: 1,000,000 USDC per member.
const FUND: i128 = 10_000_000_000_000;
const DURATION: u32 = 120;
const GRACE: u32 = 50;
const START_LEDGER: u32 = 1_000;
/// One seat index in a guild of at most four members.
const MAX_SEATS: usize = 4;
const SEQUENCES: u64 = 64;
const MAX_OPS: usize = 30;

/// Small deterministic xorshift generator, so every run exercises the same
/// sequences without an external test dependency.
struct Rng(u64);

impl Rng {
    fn new(seed: u64) -> Self {
        Rng(seed.wrapping_mul(0x9E37_79B9_7F4A_7C15) | 1)
    }

    fn next(&mut self) -> u64 {
        let mut x = self.0;
        x ^= x >> 12;
        x ^= x << 25;
        x ^= x >> 27;
        self.0 = x;
        x.wrapping_mul(0x2545_F491_4F6C_DD1D)
    }

    fn below(&mut self, n: u64) -> u64 {
        self.next() % n
    }
}

fn params(contribution: i128, seats: u32, bps: u32) -> GuildParams {
    GuildParams {
        contribution_amount: contribution,
        round_duration_ledgers: DURATION,
        grace_period_ledgers: GRACE,
        total_rounds: seats,
        collateral_bps: bps,
    }
}

#[allow(clippy::too_many_arguments)]
fn check_invariants(
    seed: u64,
    step: usize,
    env: &Env,
    client: &GuildVaultContractClient,
    contract: &Address,
    usdc: &Address,
    treasury: &Address,
    holders: &Vec<Address>,
    supply: i128,
    seats: u32,
) {
    let token_client = token::Client::new(env, usdc);

    // Invariant 1: the contract holds exactly its three balances.
    let vault = client.get_vault_balance();
    let treasury_balance = client.get_treasury_balance();
    let collateral = client.get_collateral_balance();
    assert!(vault >= 0, "seed {seed} step {step}: vault {vault}");
    assert!(
        treasury_balance >= 0,
        "seed {seed} step {step}: treasury {treasury_balance}"
    );
    assert!(
        collateral >= 0,
        "seed {seed} step {step}: collateral {collateral}"
    );
    assert_eq!(
        token_client.balance(contract),
        vault + treasury_balance + collateral,
        "seed {seed} step {step}: contract balance mismatch"
    );

    // Invariant 2 and 3: collateral backs bonds plus escrow, and every unit of
    // debt is exactly one member's claim.
    let mut expected_collateral: i128 = 0;
    let mut total_debt: i128 = 0;
    let mut total_shortfall: i128 = 0;
    let members = client.get_members();
    assert!(
        members.len() <= seats,
        "seed {seed} step {step}: too many members"
    );
    for member in members.iter() {
        let state = client.get_member(&member).unwrap();
        assert!(state.bond >= 0, "seed {seed} step {step}: negative bond");
        assert!(
            state.escrow >= 0,
            "seed {seed} step {step}: negative escrow"
        );
        assert!(state.debt >= 0, "seed {seed} step {step}: negative debt");
        assert!(
            state.shortfall >= 0,
            "seed {seed} step {step}: negative shortfall"
        );
        expected_collateral += state.bond + state.escrow;
        total_debt += state.debt;
        total_shortfall += state.shortfall;
    }
    assert_eq!(
        collateral, expected_collateral,
        "seed {seed} step {step}: collateral does not match members"
    );
    assert_eq!(
        total_debt, total_shortfall,
        "seed {seed} step {step}: debt and claims differ"
    );

    // No tokens are created or destroyed by the contract.
    let mut total: i128 = token_client.balance(contract) + token_client.balance(treasury);
    for holder in holders.iter() {
        total += token_client.balance(&holder);
    }
    assert_eq!(
        total, supply,
        "seed {seed} step {step}: token supply is not conserved"
    );
}

#[test]
fn random_sequences_keep_accounting_invariants() {
    for seed in 1..=SEQUENCES {
        let mut rng = Rng::new(seed);
        let seats = 2 + rng.below(3) as u32;
        let bps = [0u32, 2_500, 5_000, 10_000][rng.below(4) as usize];
        // From 0.1 USDC to about 5,000 USDC.
        let contribution = 1_000_000 + rng.below(500) as i128 * 100_000_000;

        let env = Env::default();
        env.mock_all_auths();
        env.ledger().set_sequence_number(START_LEDGER);

        let admin = Address::generate(&env);
        let treasury = Address::generate(&env);
        let issuer = Address::generate(&env);
        let usdc = env.register_stellar_asset_contract_v2(issuer).address();
        let contract = env.register(GuildVaultContract, ());
        let client = GuildVaultContractClient::new(&env, &contract);
        client.initialize(&admin, &treasury, &usdc, &params(contribution, seats, bps));

        let token_admin = token::StellarAssetClient::new(&env, &usdc);
        let mut holders: Vec<Address> = Vec::new(&env);
        let mut supply: i128 = 0;
        for _ in 0..MAX_SEATS {
            let holder = Address::generate(&env);
            token_admin.mint(&holder, &FUND);
            supply += FUND;
            holders.push_back(holder);
        }

        let op_count = 1 + rng.below(MAX_OPS as u64) as usize;
        for step in 0..op_count {
            let choice = rng.below(100);
            let seat = rng.below(seats as u64) as u32;
            let who = holders.get(seat).unwrap();
            match choice {
                0..=14 => {
                    let _ = client.try_join_guild(&who);
                }
                15..=20 => {
                    let _ = client.try_leave_guild(&who);
                }
                21..=50 => {
                    let _ = client.try_deposit_contribution(&who);
                }
                51..=63 => {
                    let _ = client.try_distribute_payout();
                }
                64..=73 => {
                    let _ = client.try_handle_default(&who);
                }
                74..=79 => {
                    let _ = client.try_repay_debt(&who);
                }
                80..=84 => {
                    let _ = client.try_withdraw_collateral(&who);
                }
                85..=87 => {
                    let _ = client.try_withdraw_treasury_fees();
                }
                _ => {
                    let now = env.ledger().sequence();
                    env.ledger()
                        .set_sequence_number(now + 1 + rng.below(450) as u32);
                }
            }

            check_invariants(
                seed, step, &env, &client, &contract, &usdc, &treasury, &holders, supply, seats,
            );
        }
    }
}
