mod display;
mod pool_cli;
mod utils;

use crate::error::CliError;
use crate::utils::{
    console::console_info,
    metrics::{
        determine_metrics_config, determine_metrics_config_update,
        determine_metrics_config_update_with_defaults,
    },
    pool::determine_family_update,
    user::{get_creds_for_profile, shorten_to_sdk_endpoint},
};

use pool_cli::*;
use utils::{
    determine_provisioning_create, determine_provisioning_update, determine_reserved_memory_update,
    missing_pool_update_args,
};

pub async fn run(
    api_key: Option<String>,
    endpoint: Option<String>,
    operation: momento_cli_opts::CapacityPoolCommand,
    args: momento_cli_opts::Momento,
) -> Result<(), CliError> {
    let creds = get_creds_for_profile(&args.profile).await?;
    let credential_provider = creds.override_and_authenticate(api_key, endpoint)?;

    let api_endpoint = credential_provider.cache_http_endpoint().to_string();
    let auth_token = credential_provider.auth_token().to_string();
    match operation {
        momento_cli_opts::CapacityPoolCommand::Create {
            name,
            instance_type,
            shard_count,
            reserved_memory_percent,
            replicas_per_shard,
            capacity_gib,
            zones,
            family,
            metrics_iam_role,
            metrics_aws_region,
            disable_metrics,
        } => {
            let provisioning = determine_provisioning_create(
                instance_type,
                shard_count,
                replicas_per_shard,
                capacity_gib,
                family,
                zones,
                reserved_memory_percent,
            )?;
            let metrics_config =
                determine_metrics_config(metrics_iam_role, metrics_aws_region, disable_metrics)?;
            create_pool(api_endpoint, auth_token, name, provisioning, metrics_config).await?
        }
        momento_cli_opts::CapacityPoolCommand::GetStatus { name } => {
            get_status(api_endpoint, auth_token, name).await?
        }
        momento_cli_opts::CapacityPoolCommand::Describe { name } => {
            describe_pool(api_endpoint, auth_token, name).await?
        }
        momento_cli_opts::CapacityPoolCommand::Update {
            name,
            instance_type,
            shard_count,
            reserved_memory_percent,
            default_reserved_memory,
            replicas_per_shard,
            capacity_gib,
            zones,
            family_name,
            default_family,
            metrics_iam_role,
            metrics_aws_region,
            default_metrics_aws_region,
            disable_metrics,
            remove_metrics_config,
        } => {
            let metrics_config_inputs = determine_metrics_config_update(
                metrics_iam_role,
                metrics_aws_region,
                default_metrics_aws_region,
                disable_metrics,
                remove_metrics_config,
            )?;
            let family = determine_family_update(family_name, default_family);
            let reserved_memory_percent =
                determine_reserved_memory_update(reserved_memory_percent, default_reserved_memory);
            if instance_type.is_none()
                && shard_count.is_none()
                && reserved_memory_percent.is_none()
                && replicas_per_shard.is_none()
                && capacity_gib.is_none()
                && zones.is_empty()
                && family.is_none()
                && metrics_config_inputs.is_none()
            {
                return Err(missing_pool_update_args());
            }
            let existing_pool =
                fetch_pool(api_endpoint.clone(), auth_token.clone(), name.clone()).await?;
            let provisioning_mode = existing_pool.provisioning.mode();
            let provisioning_update = determine_provisioning_update(
                provisioning_mode,
                instance_type,
                shard_count,
                replicas_per_shard,
                capacity_gib,
                family,
                zones,
                reserved_memory_percent,
            )?;
            let metrics_config = determine_metrics_config_update_with_defaults(
                metrics_config_inputs,
                existing_pool.metrics_config,
                default_metrics_aws_region,
            )?;
            update_pool(
                api_endpoint,
                auth_token,
                name,
                provisioning_mode,
                provisioning_update,
                metrics_config,
            )
            .await?
        }
        momento_cli_opts::CapacityPoolCommand::Delete { name } => {
            delete_pool(api_endpoint, auth_token, name).await?
        }
        momento_cli_opts::CapacityPoolCommand::List {} => {
            list_pools(api_endpoint, auth_token).await?
        }
        momento_cli_opts::CapacityPoolCommand::Discover { operation } => {
            let sdk_endpoint = shorten_to_sdk_endpoint(&api_endpoint); // TODO return from SDK instead, like .cache_http_endpoint()
            console_info!("Discovering at {sdk_endpoint} under your account...");
            match operation {
                momento_cli_opts::CapacityPoolDiscoverCommand::Families {} => {
                    discover_families(api_endpoint, auth_token).await?
                }
                momento_cli_opts::CapacityPoolDiscoverCommand::InstanceTypes {} => {
                    discover_instance_types(api_endpoint, auth_token).await?
                }
            }
        }
    }
    Ok(())
}
