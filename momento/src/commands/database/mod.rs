mod database_cli;
mod display;
mod utils;

use crate::error::CliError;
use crate::utils::{
    metrics::{
        determine_metrics_config, determine_metrics_config_update,
        determine_metrics_config_update_with_defaults, CustomerMetricsConfig,
    },
    user::get_creds_for_profile,
};

use database_cli::*;

pub async fn run(
    api_key: Option<String>,
    endpoint: Option<String>,
    operation: momento_cli_opts::DatabaseCommand,
    args: momento_cli_opts::Momento,
) -> Result<(), CliError> {
    let creds = get_creds_for_profile(&args.profile).await?;
    let credential_provider = creds.override_and_authenticate(api_key, endpoint)?;

    let api_endpoint = credential_provider.cache_http_endpoint().to_string();
    let valkey_hostname = credential_provider.valkey_hostname().to_string();
    let auth_token = credential_provider.auth_token().to_string();

    match operation {
        momento_cli_opts::DatabaseCommand::Create {
            pool_name,
            name,
            metrics_iam_role,
            metrics_aws_region,
            disable_metrics,
        } => {
            let metrics_config =
                determine_metrics_config(metrics_iam_role, metrics_aws_region, disable_metrics)?;
            create_database(
                api_endpoint,
                valkey_hostname,
                auth_token,
                pool_name,
                name,
                metrics_config,
            )
            .await?
        }
        momento_cli_opts::DatabaseCommand::Describe { name } => {
            describe_database(api_endpoint, valkey_hostname, auth_token, name).await?
        }
        momento_cli_opts::DatabaseCommand::Update {
            name,
            metrics_iam_role,
            metrics_aws_region,
            default_metrics_aws_region,
            disable_metrics,
            remove_metrics_config,
        } => {
            let mut metrics_config = determine_metrics_config_update(
                metrics_iam_role,
                metrics_aws_region,
                default_metrics_aws_region,
                disable_metrics,
                remove_metrics_config,
            )?;
            if let Some(CustomerMetricsConfig::CloudWatch {
                customer_iam_role,
                region,
            }) = &metrics_config
            {
                if customer_iam_role.is_none() || (!default_metrics_aws_region && region.is_none())
                {
                    let existing_metrics_config = fetch_database_metrics_config(
                        api_endpoint.clone(),
                        auth_token.clone(),
                        name.clone(),
                    )
                    .await?;
                    metrics_config = determine_metrics_config_update_with_defaults(
                        metrics_config,
                        existing_metrics_config,
                        default_metrics_aws_region,
                    )?;
                }
            }
            update_database(api_endpoint, auth_token, name, metrics_config).await?
        }
        momento_cli_opts::DatabaseCommand::Delete { name } => {
            delete_database(api_endpoint, auth_token, name).await?
        }
        momento_cli_opts::DatabaseCommand::List {} => {
            list_databases(api_endpoint, valkey_hostname, auth_token).await?
        }
    }
    Ok(())
}
