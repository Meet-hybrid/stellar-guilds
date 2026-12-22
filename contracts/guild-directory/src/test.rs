use crate::{Error, GuildDirectoryContract, GuildDirectoryContractClient};
use guild_vault::{GuildParams, GuildVaultContract, GuildVaultContractClient};
use soroban_sdk::testutils::Address as _;
use soroban_sdk::{Address, Env, String};

const CONTRIBUTION: i128 = 1_000_000_000;

/// Deploy and initialize one real guild vault. Returns (admin, vault address).
fn setup_vault(env: &Env) -> (Address, Address) {
    let admin = Address::generate(env);
    let treasury = Address::generate(env);
    let issuer = Address::generate(env);
    let usdc = env.register_stellar_asset_contract_v2(issuer).address();
    let vault = env.register(GuildVaultContract, ());
    GuildVaultContractClient::new(env, &vault).initialize(
        &admin,
        &treasury,
        &usdc,
        &GuildParams {
            contribution_amount: CONTRIBUTION,
            round_duration_ledgers: 120,
            grace_period_ledgers: 50,
            total_rounds: 2,
            collateral_bps: 10_000,
        },
    );
    (admin, vault)
}

fn setup_directory(env: &Env) -> GuildDirectoryContractClient<'static> {
    env.mock_all_auths();
    let directory = env.register(GuildDirectoryContract, ());
    GuildDirectoryContractClient::new(env, &directory)
}

fn s(env: &Env, value: &str) -> String {
    String::from_str(env, value)
}

#[test]
fn test_register_lists_guild_with_vault_admin() {
    let env = Env::default();
    let directory = setup_directory(&env);
    let (admin, vault) = setup_vault(&env);

    directory.register(&vault, &s(&env, "Lagos Circle"), &s(&env, "Weekly savers"));

    let entry = directory.get_entry(&vault).unwrap();
    assert_eq!(entry.guild, vault);
    assert_eq!(entry.admin, admin);
    assert_eq!(entry.name, s(&env, "Lagos Circle"));
    assert_eq!(entry.description, s(&env, "Weekly savers"));

    assert_eq!(directory.guild_count(), 1);
    let page = directory.list(&0, &10);
    assert_eq!(page.len(), 1);
    assert_eq!(page.get(0).unwrap(), entry);
}

#[test]
fn test_get_entry_missing_returns_none() {
    let env = Env::default();
    let directory = setup_directory(&env);
    let guild = Address::generate(&env);

    assert!(directory.get_entry(&guild).is_none());
    assert_eq!(directory.guild_count(), 0);
}

#[test]
fn test_register_requires_vault_admin_auth() {
    let env = Env::default();
    let directory = setup_directory(&env);
    let (_, vault) = setup_vault(&env);

    // No signature: listing must fail and leave the directory empty.
    env.mock_auths(&[]);
    assert!(directory
        .try_register(&vault, &s(&env, "No auth"), &s(&env, "No signature"))
        .is_err());
    assert_eq!(directory.guild_count(), 0);
    assert!(directory.get_entry(&vault).is_none());
}

#[test]
fn test_register_rejects_duplicate() {
    let env = Env::default();
    let directory = setup_directory(&env);
    let (_, vault) = setup_vault(&env);

    directory.register(&vault, &s(&env, "First"), &s(&env, "One"));
    assert_eq!(
        directory.try_register(&vault, &s(&env, "Second"), &s(&env, "Two")),
        Err(Ok(Error::AlreadyRegistered))
    );
    // The first listing is unchanged and the list has one entry.
    let entry = directory.get_entry(&vault).unwrap();
    assert_eq!(entry.name, s(&env, "First"));
    assert_eq!(directory.guild_count(), 1);
    assert_eq!(directory.list(&0, &10).len(), 1);
}

#[test]
fn test_register_rejects_empty_or_long_name() {
    let env = Env::default();
    let directory = setup_directory(&env);
    let (_, vault) = setup_vault(&env);

    let empty = s(&env, "");
    assert_eq!(
        directory.try_register(&vault, &empty, &s(&env, "ok")),
        Err(Ok(Error::InvalidName))
    );

    let long = "a".repeat(65);
    assert_eq!(
        directory.try_register(&vault, &s(&env, &long), &s(&env, "ok")),
        Err(Ok(Error::InvalidName))
    );
    assert_eq!(directory.guild_count(), 0);
    assert!(directory.get_entry(&vault).is_none());
}

#[test]
fn test_register_rejects_long_description() {
    let env = Env::default();
    let directory = setup_directory(&env);
    let (_, vault) = setup_vault(&env);

    let long = "d".repeat(257);
    assert_eq!(
        directory.try_register(&vault, &s(&env, "Name"), &s(&env, &long)),
        Err(Ok(Error::DescriptionTooLong))
    );
    assert_eq!(directory.guild_count(), 0);
    assert!(directory.get_entry(&vault).is_none());
}

#[test]
fn test_register_accepts_boundary_lengths() {
    let env = Env::default();
    let directory = setup_directory(&env);
    let (_, vault) = setup_vault(&env);

    let name = "n".repeat(64);
    let description = "d".repeat(256);
    directory.register(&vault, &s(&env, &name), &s(&env, &description));

    let entry = directory.get_entry(&vault).unwrap();
    assert_eq!(entry.name, s(&env, &name));
    assert_eq!(entry.description, s(&env, &description));
}

#[test]
fn test_register_rejects_guild_that_is_not_a_vault() {
    let env = Env::default();
    let directory = setup_directory(&env);
    let not_a_vault = Address::generate(&env);

    assert!(directory
        .try_register(&not_a_vault, &s(&env, "Fake"), &s(&env, "Not a vault"))
        .is_err());
    assert_eq!(directory.guild_count(), 0);
    assert!(directory.get_entry(&not_a_vault).is_none());
}

#[test]
fn test_update_changes_listing() {
    let env = Env::default();
    let directory = setup_directory(&env);
    let (admin, vault) = setup_vault(&env);

    directory.register(&vault, &s(&env, "Old name"), &s(&env, "Old text"));
    directory.update(&vault, &s(&env, "New name"), &s(&env, "New text"));

    let entry = directory.get_entry(&vault).unwrap();
    assert_eq!(entry.admin, admin);
    assert_eq!(entry.name, s(&env, "New name"));
    assert_eq!(entry.description, s(&env, "New text"));
    assert_eq!(directory.guild_count(), 1);
    assert_eq!(directory.list(&0, &10).get(0).unwrap(), entry);
}

#[test]
fn test_update_unregistered_guild_fails() {
    let env = Env::default();
    let directory = setup_directory(&env);
    let (_, vault) = setup_vault(&env);

    assert_eq!(
        directory.try_update(&vault, &s(&env, "Name"), &s(&env, "Text")),
        Err(Ok(Error::NotRegistered))
    );
    assert_eq!(directory.guild_count(), 0);
}

#[test]
fn test_update_requires_admin_auth() {
    let env = Env::default();
    let directory = setup_directory(&env);
    let (_, vault) = setup_vault(&env);

    directory.register(&vault, &s(&env, "Name"), &s(&env, "Text"));
    env.mock_auths(&[]);
    assert!(directory
        .try_update(&vault, &s(&env, "Changed"), &s(&env, "Changed"))
        .is_err());

    let entry = directory.get_entry(&vault).unwrap();
    assert_eq!(entry.name, s(&env, "Name"));
    assert_eq!(entry.description, s(&env, "Text"));
}

#[test]
fn test_update_validates_text() {
    let env = Env::default();
    let directory = setup_directory(&env);
    let (_, vault) = setup_vault(&env);

    directory.register(&vault, &s(&env, "Name"), &s(&env, "Text"));
    assert_eq!(
        directory.try_update(&vault, &s(&env, ""), &s(&env, "Text")),
        Err(Ok(Error::InvalidName))
    );

    let long = "d".repeat(257);
    assert_eq!(
        directory.try_update(&vault, &s(&env, "Name"), &s(&env, &long)),
        Err(Ok(Error::DescriptionTooLong))
    );

    let entry = directory.get_entry(&vault).unwrap();
    assert_eq!(entry.name, s(&env, "Name"));
    assert_eq!(entry.description, s(&env, "Text"));
}

#[test]
fn test_unregister_removes_listing_and_keeps_order() {
    let env = Env::default();
    let directory = setup_directory(&env);
    let (_, first) = setup_vault(&env);
    let (_, second) = setup_vault(&env);
    let (_, third) = setup_vault(&env);

    directory.register(&first, &s(&env, "First"), &s(&env, "1"));
    directory.register(&second, &s(&env, "Second"), &s(&env, "2"));
    directory.register(&third, &s(&env, "Third"), &s(&env, "3"));

    directory.unregister(&second);

    assert!(directory.get_entry(&second).is_none());
    assert_eq!(directory.guild_count(), 2);
    let page = directory.list(&0, &10);
    assert_eq!(page.len(), 2);
    assert_eq!(page.get(0).unwrap().guild, first);
    assert_eq!(page.get(1).unwrap().guild, third);

    // A removed guild can register again, at the end of the list.
    directory.register(&second, &s(&env, "Back again"), &s(&env, "2"));
    let page = directory.list(&0, &10);
    assert_eq!(page.len(), 3);
    assert_eq!(page.get(2).unwrap().guild, second);
}

#[test]
fn test_unregister_unregistered_guild_fails() {
    let env = Env::default();
    let directory = setup_directory(&env);
    let (_, vault) = setup_vault(&env);

    assert_eq!(
        directory.try_unregister(&vault),
        Err(Ok(Error::NotRegistered))
    );
    assert_eq!(directory.guild_count(), 0);
}

#[test]
fn test_unregister_requires_admin_auth() {
    let env = Env::default();
    let directory = setup_directory(&env);
    let (_, vault) = setup_vault(&env);

    directory.register(&vault, &s(&env, "Name"), &s(&env, "Text"));
    env.mock_auths(&[]);
    assert!(directory.try_unregister(&vault).is_err());

    assert!(directory.get_entry(&vault).is_some());
    assert_eq!(directory.guild_count(), 1);
}

#[test]
fn test_list_paginates_in_registration_order() {
    let env = Env::default();
    let directory = setup_directory(&env);
    let (_, a) = setup_vault(&env);
    let (_, b) = setup_vault(&env);
    let (_, c) = setup_vault(&env);

    directory.register(&a, &s(&env, "A"), &s(&env, "1"));
    directory.register(&b, &s(&env, "B"), &s(&env, "2"));
    directory.register(&c, &s(&env, "C"), &s(&env, "3"));

    let first = directory.list(&0, &2);
    assert_eq!(first.len(), 2);
    assert_eq!(first.get(0).unwrap().guild, a);
    assert_eq!(first.get(1).unwrap().guild, b);

    let second = directory.list(&2, &2);
    assert_eq!(second.len(), 1);
    assert_eq!(second.get(0).unwrap().guild, c);

    // Start at the end returns an empty page.
    assert_eq!(directory.list(&3, &1).len(), 0);
}

#[test]
fn test_list_rejects_invalid_page() {
    let env = Env::default();
    let directory = setup_directory(&env);
    let (_, vault) = setup_vault(&env);
    directory.register(&vault, &s(&env, "Name"), &s(&env, "Text"));

    assert_eq!(directory.try_list(&0, &0), Err(Ok(Error::InvalidPage)));
    assert_eq!(directory.try_list(&0, &21), Err(Ok(Error::InvalidPage)));
    assert_eq!(directory.try_list(&2, &1), Err(Ok(Error::InvalidPage)));
}
