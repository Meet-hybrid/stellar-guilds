#![no_std]

//! # Stellar Guilds — guild directory
//!
//! A public, permissionless registry of guild vaults. A guild's admin lists it
//! with a name and a description, and the directory proves that admin comes
//! from the vault itself: it reads `get_config().admin` from the guild vault
//! and requires that address's signature. No operator decides who is listed.
//!
//! Each listing is controlled only by the guild's admin:
//!
//! * `register` — list a guild. One listing per guild.
//! * `update` — change the name and description.
//! * `unregister` — remove the listing.
//!
//! Reads are paginated (`list`) so a client never loads every entry at once.
//! The directory holds no funds and has no admin of its own.

mod types;

#[cfg(test)]
mod test;

pub use types::*;

use soroban_sdk::{
    contract, contractclient, contractevent, contractimpl, Address, Env, String, Vec,
};

/// The one guild-vault function the directory calls. Declared here instead of
/// linking the vault crate, so the two contracts ship separate specs.
#[contractclient(name = "GuildVaultClient")]
pub trait GuildVaultConfigInterface {
    fn get_config(env: Env) -> VaultConfig;
}

/// Emitted when a guild is listed.
#[contractevent]
#[derive(Clone, Debug, Eq, PartialEq)]
pub struct Registered {
    #[topic]
    pub guild: Address,
    pub admin: Address,
    pub name: String,
}

/// Emitted when a listing is changed.
#[contractevent]
#[derive(Clone, Debug, Eq, PartialEq)]
pub struct Updated {
    #[topic]
    pub guild: Address,
    pub name: String,
}

/// Emitted when a listing is removed.
#[contractevent]
#[derive(Clone, Debug, Eq, PartialEq)]
pub struct Unregistered {
    #[topic]
    pub guild: Address,
}

#[contract]
pub struct GuildDirectoryContract;

#[contractimpl]
impl GuildDirectoryContract {
    /// List a guild. The caller must be the admin recorded by the guild vault.
    pub fn register(
        env: Env,
        guild: Address,
        name: String,
        description: String,
    ) -> Result<(), Error> {
        validate(&name, &description)?;

        if env
            .storage()
            .persistent()
            .has(&DataKey::Entry(guild.clone()))
        {
            return Err(Error::AlreadyRegistered);
        }

        // The vault is the source of truth for who controls the guild. An
        // uninitialized or non-vault address fails here.
        let admin = GuildVaultClient::new(&env, &guild).get_config().admin;
        admin.require_auth();

        let entry = DirectoryEntry {
            guild: guild.clone(),
            admin: admin.clone(),
            name: name.clone(),
            description,
        };
        store_entry(&env, &entry);

        let mut list = load_list(&env);
        list.push_back(guild.clone());
        store_list(&env, &list);
        bump_instance(&env);

        Registered { guild, admin, name }.publish(&env);
        Ok(())
    }

    /// Change the name and description of a listed guild. Admin auth required.
    pub fn update(
        env: Env,
        guild: Address,
        name: String,
        description: String,
    ) -> Result<(), Error> {
        validate(&name, &description)?;

        let mut entry = load_entry(&env, &guild)?;
        entry.admin.require_auth();

        entry.name = name.clone();
        entry.description = description;
        store_entry(&env, &entry);
        bump_instance(&env);

        Updated { guild, name }.publish(&env);
        Ok(())
    }

    /// Remove a guild's listing. Admin auth required.
    pub fn unregister(env: Env, guild: Address) -> Result<(), Error> {
        let entry = load_entry(&env, &guild)?;
        entry.admin.require_auth();

        let mut list = load_list(&env);
        let mut index: Option<u32> = None;
        for (i, address) in list.iter().enumerate() {
            if address == guild {
                index = Some(i as u32);
                break;
            }
        }
        let index = index.ok_or(Error::NotRegistered)?;
        list.remove(index);
        store_list(&env, &list);
        env.storage()
            .persistent()
            .remove(&DataKey::Entry(guild.clone()));
        bump_instance(&env);

        Unregistered { guild }.publish(&env);
        Ok(())
    }

    /// One listing, if the guild is registered.
    pub fn get_entry(env: Env, guild: Address) -> Option<DirectoryEntry> {
        let key = DataKey::Entry(guild);
        let entry: Option<DirectoryEntry> = env.storage().persistent().get(&key);
        if entry.is_some() {
            env.storage()
                .persistent()
                .extend_ttl(&key, STORAGE_THRESHOLD, STORAGE_EXTEND_TO);
        }
        entry
    }

    /// A page of listings, in registration order. `limit` is 1 to 20.
    pub fn list(env: Env, start: u32, limit: u32) -> Result<Vec<DirectoryEntry>, Error> {
        if limit == 0 || limit > MAX_PAGE_SIZE {
            return Err(Error::InvalidPage);
        }

        let list = load_list(&env);
        let total = list.len();
        if start > total {
            return Err(Error::InvalidPage);
        }

        let end = start.saturating_add(limit).min(total);
        let mut page = Vec::new(&env);
        for i in start..end {
            let guild = list.get(i).ok_or(Error::NotRegistered)?;
            page.push_back(load_entry(&env, &guild)?);
        }
        Ok(page)
    }

    /// Number of listed guilds.
    pub fn guild_count(env: Env) -> u32 {
        load_list(&env).len()
    }
}

fn validate(name: &String, description: &String) -> Result<(), Error> {
    if name.is_empty() || name.len() > MAX_NAME_LEN {
        return Err(Error::InvalidName);
    }
    if description.len() > MAX_DESCRIPTION_LEN {
        return Err(Error::DescriptionTooLong);
    }
    Ok(())
}

fn bump_instance(env: &Env) {
    env.storage()
        .instance()
        .extend_ttl(STORAGE_THRESHOLD, STORAGE_EXTEND_TO);
}

fn load_entry(env: &Env, guild: &Address) -> Result<DirectoryEntry, Error> {
    let key = DataKey::Entry(guild.clone());
    let entry: DirectoryEntry = env
        .storage()
        .persistent()
        .get(&key)
        .ok_or(Error::NotRegistered)?;
    env.storage()
        .persistent()
        .extend_ttl(&key, STORAGE_THRESHOLD, STORAGE_EXTEND_TO);
    Ok(entry)
}

fn store_entry(env: &Env, entry: &DirectoryEntry) {
    let key = DataKey::Entry(entry.guild.clone());
    env.storage().persistent().set(&key, entry);
    env.storage()
        .persistent()
        .extend_ttl(&key, STORAGE_THRESHOLD, STORAGE_EXTEND_TO);
}

fn load_list(env: &Env) -> Vec<Address> {
    let key = DataKey::GuildList;
    let list: Vec<Address> = env
        .storage()
        .persistent()
        .get(&key)
        .unwrap_or_else(|| Vec::new(env));
    if env.storage().persistent().has(&key) {
        env.storage()
            .persistent()
            .extend_ttl(&key, STORAGE_THRESHOLD, STORAGE_EXTEND_TO);
    }
    list
}

fn store_list(env: &Env, list: &Vec<Address>) {
    let key = DataKey::GuildList;
    env.storage().persistent().set(&key, list);
    env.storage()
        .persistent()
        .extend_ttl(&key, STORAGE_THRESHOLD, STORAGE_EXTEND_TO);
}
