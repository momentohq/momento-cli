use log::debug;

mod cache_cli;
mod utils;

use crate::{
    error::CliError,
    utils::{
        client::get_cache_client,
        user::{determine_cache_name, determine_ttl, get_creds_for_profile},
    },
};

use cache_cli::*;

pub async fn run(
    api_key: Option<String>,
    endpoint: Option<String>,
    operation: momento_cli_opts::CacheCommand,
    args: momento_cli_opts::Momento,
) -> Result<(), CliError> {
    let creds = get_creds_for_profile(&args.profile).await?;
    let credential_provider = creds.override_and_authenticate(api_key, endpoint)?;
    let client = get_cache_client(credential_provider).await?;

    match operation {
        momento_cli_opts::CacheCommand::Create {
            cache_name_option,
            cache_name,
            cache_name_option_for_backward_compatibility,
        } => {
            let cache_name = cache_name
                .or(cache_name_option)
                .or(cache_name_option_for_backward_compatibility)
                .expect("The argument group guarantees 1 or the other");
            create_cache(client, cache_name.clone()).await?;
            debug!("created legacy cache {cache_name}")
        }
        momento_cli_opts::CacheCommand::SetDefault {
            cache_name_option,
            cache_name,
            ttl_seconds,
        } => {
            let cache_name = cache_name
                .or(cache_name_option)
                .expect("The argument group guarantees 1 or the other");
            set_default_cache(client, &args.profile, cache_name.clone(), ttl_seconds).await?;
            debug!("set default legacy cache {cache_name} with TTL {ttl_seconds}")
        }
        momento_cli_opts::CacheCommand::Delete {
            cache_name,
            cache_name_option,
            cache_name_option_for_backward_compatibility,
        } => {
            let cache_name = cache_name
                .or(cache_name_option)
                .or(cache_name_option_for_backward_compatibility)
                .expect("The argument group guarantees 1 or the other");
            delete_cache(client, cache_name.clone()).await?;
            debug!("deleted legacy cache {}", cache_name)
        }
        momento_cli_opts::CacheCommand::List {} => list_caches(client).await?,
        momento_cli_opts::CacheCommand::Flush {
            cache_name,
            cache_name_option,
        } => {
            let cache_name = cache_name
                .or(cache_name_option)
                .expect("The argument group guarantees 1 or the other");
            flush_cache(client, cache_name).await?
        }
        momento_cli_opts::CacheCommand::Set {
            cache_name,
            cache_name_option_for_backward_compatibility,
            key,
            key_option,
            value,
            value_option,
            ttl_seconds,
        } => {
            let cache_name = determine_cache_name(
                &args.profile,
                "--cache",
                cache_name,
                cache_name_option_for_backward_compatibility,
            )
            .await?;
            let key = key
                .or(key_option)
                .expect("The argument group guarantees 1 or the other");
            let value = value
                .or(value_option)
                .expect("The argument group guarantees 1 or the other");
            set(
                client,
                cache_name,
                key,
                value,
                determine_ttl(&args.profile, ttl_seconds).await?,
            )
            .await?
        }
        momento_cli_opts::CacheCommand::Get {
            cache_name,
            cache_name_option_for_backward_compatibility,
            key,
            key_option,
        } => {
            let cache_name = determine_cache_name(
                &args.profile,
                "--cache",
                cache_name,
                cache_name_option_for_backward_compatibility,
            )
            .await?;
            let key = key
                .or(key_option)
                .expect("The argument group guarantees 1 or the other");
            get(client, cache_name, key).await?;
        }
        momento_cli_opts::CacheCommand::DeleteItem {
            cache_name,
            cache_name_option_for_backward_compatibility,
            key,
            key_option,
        } => {
            let cache_name = determine_cache_name(
                &args.profile,
                "--cache",
                cache_name,
                cache_name_option_for_backward_compatibility,
            )
            .await?;
            let key = key
                .or(key_option)
                .expect("The argument group guarantees 1 or the other");
            delete_key(client, cache_name, key).await?;
        }
    }
    Ok(())
}
