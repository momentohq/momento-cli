mod display;
mod pool_cli;
mod utils;

use crate::error::CliError;
use crate::utils::{
    console::console_info,
    pool::determine_family_update,
    user::{get_creds_for_profile, shorten_to_sdk_endpoint},
};

use pool_cli::*;
use utils::{
    determine_provisioning_create, determine_provisioning_update, missing_pool_update_args,
};

pub async fn run(
    api_key: Option<String>,
    endpoint: Option<String>,
    operation: momento_cli_opts::ObjectStorePoolCommand,
    args: momento_cli_opts::Momento,
) -> Result<(), CliError> {
    let creds = get_creds_for_profile(&args.profile).await?;
    let credential_provider = creds.override_and_authenticate(api_key, endpoint)?;

    let api_endpoint = credential_provider.cache_http_endpoint().to_string();
    let auth_token = credential_provider.auth_token().to_string();

    match operation {
        momento_cli_opts::ObjectStorePoolCommand::Create {
            name,
            instance_type,
            shard_count,
            replicas_per_shard,
            capacity_gib,
            family,
            zones,
        } => {
            let provisioning = determine_provisioning_create(
                instance_type,
                shard_count,
                replicas_per_shard,
                capacity_gib,
                family,
                zones,
            )?;
            create_pool(api_endpoint, auth_token, name, provisioning).await?
        }
        momento_cli_opts::ObjectStorePoolCommand::GetStatus { name } => {
            get_status(api_endpoint, auth_token, name).await?
        }
        momento_cli_opts::ObjectStorePoolCommand::Describe { name } => {
            describe_pool(api_endpoint, auth_token, name).await?
        }
        momento_cli_opts::ObjectStorePoolCommand::Update {
            name,
            instance_type,
            shard_count,
            replicas_per_shard,
            capacity_gib,
            family_name,
            default_family,
            zones,
        } => {
            let family = determine_family_update(family_name, default_family);
            if instance_type.is_none()
                && shard_count.is_none()
                && replicas_per_shard.is_none()
                && capacity_gib.is_none()
                && zones.is_empty()
                && family.is_none()
            {
                return Err(missing_pool_update_args());
            }
            let existing_pool =
                fetch_pool(api_endpoint.clone(), auth_token.clone(), name.clone()).await?;
            let provisioning_update = determine_provisioning_update(
                existing_pool.provisioning.mode(),
                instance_type,
                shard_count,
                replicas_per_shard,
                capacity_gib,
                family,
                zones,
            )?;
            update_pool(api_endpoint, auth_token, name, provisioning_update).await?;
        }
        momento_cli_opts::ObjectStorePoolCommand::Delete { name } => {
            delete_pool(api_endpoint, auth_token, name).await?
        }
        momento_cli_opts::ObjectStorePoolCommand::List {} => {
            list_pools(api_endpoint, auth_token).await?
        }
        momento_cli_opts::ObjectStorePoolCommand::Discover { operation } => {
            let sdk_endpoint = shorten_to_sdk_endpoint(&api_endpoint); // TODO return from SDK instead, like .cache_http_endpoint()
            console_info!("Discovering at {sdk_endpoint} under your account...");
            match operation {
                momento_cli_opts::ObjectStorePoolDiscoverCommand::Families {} => {
                    discover_families(api_endpoint, auth_token).await?
                }
                momento_cli_opts::ObjectStorePoolDiscoverCommand::InstanceTypes {} => {
                    discover_instance_types(api_endpoint, auth_token).await?
                }
            }
        }
    }
    Ok(())
}
