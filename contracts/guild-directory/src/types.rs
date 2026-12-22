use soroban_sdk::{contracterror, contracttype, Address, String};

/// Longest accepted guild name, in bytes.
pub const MAX_NAME_LEN: u32 = 64;
/// Longest accepted guild description, in bytes.
pub const MAX_DESCRIPTION_LEN: u32 = 256;
/// Largest page `list` returns in one call.
pub const MAX_PAGE_SIZE: u32 = 20;

/// Persistent entries are bumped once they are this close to archival.
pub const STORAGE_THRESHOLD: u32 = 1_000;
/// Persistent entries are bumped to live this many ledgers (~30 days).
pub const STORAGE_EXTEND_TO: u32 = 518_400;

/// Storage keys for the directory.
#[contracttype]
#[derive(Clone, Debug, Eq, PartialEq)]
pub enum DataKey {
    /// `Vec<Address>` of registered guilds in registration order.
    GuildList,
    /// One directory entry, keyed by guild vault address.
    Entry(Address),
}

/// Mirror of the guild vault's `GuildConfig` (`contracts/guild-vault/src/types.rs`).
/// The directory reads only `admin`, but the whole struct must match the vault's
/// return type so the call decodes.
#[contracttype]
#[derive(Clone, Debug, Eq, PartialEq)]
pub struct VaultConfig {
    pub admin: Address,
    pub treasury: Address,
    pub usdc_token: Address,
    pub contribution_amount: i128,
    pub round_duration_ledgers: u32,
    pub grace_period_ledgers: u32,
    pub total_rounds: u32,
    pub collateral_bps: u32,
    pub bond_amount: i128,
}

/// One listing. The admin is read from the guild vault when the entry is
/// written, never supplied by the caller.
#[contracttype]
#[derive(Clone, Debug, Eq, PartialEq)]
pub struct DirectoryEntry {
    /// Guild vault contract address.
    pub guild: Address,
    /// Admin recorded by the guild vault at registration or last update.
    pub admin: Address,
    /// Short display name.
    pub name: String,
    /// Free text, at most 256 bytes.
    pub description: String,
}

/// Typed contract errors. Every variant is reachable and tested.
#[contracterror]
#[derive(Copy, Clone, Debug, Eq, PartialEq, PartialOrd, Ord)]
#[repr(u32)]
pub enum Error {
    /// The guild already has a listing.
    AlreadyRegistered = 1,
    /// The guild has no listing.
    NotRegistered = 2,
    /// The name is empty or longer than 64 bytes.
    InvalidName = 3,
    /// The description is longer than 256 bytes.
    DescriptionTooLong = 4,
    /// The requested page is invalid.
    InvalidPage = 5,
}
