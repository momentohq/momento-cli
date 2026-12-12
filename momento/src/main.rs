use std::{panic, process::exit};

use clap::Parser;
use env_logger::Env;
use error::CliError;
use log::{error, warn, LevelFilter};
use momento::MomentoError;
use momento_cli_opts::{CloudLinterArgs, PreviewCommand};
use std::time::{SystemTime, UNIX_EPOCH};

use crate::utils::console::console_info;

mod commands;
mod config;
mod error;
mod utils;

async fn run_momento_command(args: momento_cli_opts::Momento) -> Result<(), CliError> {
    let now = SystemTime::now()
        .duration_since(UNIX_EPOCH)
        .map_err(|error| {
            CliError::new("The system clock is before 1970.").with_details(error.to_string())
        })?
        .as_secs();
    match args.command.clone() {
        momento_cli_opts::Subcommand::ApiKey { api_key, operation } => {
            commands::api_key::run(api_key, operation, args, now).await?
        }
        momento_cli_opts::Subcommand::Role { api_key, operation } => {
            commands::custom_role::run(api_key, operation, args).await?
        }
        momento_cli_opts::Subcommand::Cache {
            api_key,
            endpoint,
            operation,
        } => commands::cache::run(api_key, endpoint, operation, args).await?,
        momento_cli_opts::Subcommand::Topic {
            api_key,
            endpoint,
            operation,
        } => commands::topic::run(api_key, endpoint, operation, args).await?,
        momento_cli_opts::Subcommand::Configure {
            quick: _, // deprecated 2026-10-09 when `configure` stopped creating a Serverless Cache (now legacy)
            api_key_and_endpoint,
            disposable_token,
        } => {
            commands::configure::configure_cli::configure_momento(
                &args.profile,
                api_key_and_endpoint,
                disposable_token,
            )
            .await?
        }
        momento_cli_opts::Subcommand::Account { operation } => match operation {
            // This command has been removed. It now just prints out an error message.
            momento_cli_opts::AccountCommand::Signup {
                signup_operation: _,
            } => commands::account::signup_decommissioned().await?,
        },
        momento_cli_opts::Subcommand::Preview { operation } => match operation {
            PreviewCommand::Pool(_) => {
                return Err(CliError::new(
                    "Momento Cache capacity pools have been released! 🎉 \
                     Please use `momento pool` without the `preview`.",
                ))
            }
            PreviewCommand::Database(_) => {
                return Err(CliError::new(
                    "Momento Cache databases have been released! 🎉 \
                     Please use `momento database` without the `preview`.",
                ))
            }
            PreviewCommand::CloudLinter(CloudLinterArgs {
                region,
                enable_ddb_ttl_check,
                resource,
                metric_collection_rate,
                enable_gsi,
                enable_s3,
                enable_api_gateway,
                metric_start_date,
                metric_end_date,
            }) => {
                commands::cloud_linter::linter_cli::run_cloud_linter(
                    region,
                    enable_ddb_ttl_check,
                    enable_gsi,
                    enable_s3,
                    enable_api_gateway,
                    resource,
                    metric_collection_rate,
                    metric_start_date,
                    metric_end_date,
                )
                .await?;
            }
            PreviewCommand::Function {
                api_key,
                endpoint,
                operation,
            } => commands::function::run(api_key, endpoint, operation, args).await?,
        },
        momento_cli_opts::Subcommand::Pool {
            api_key,
            endpoint,
            operation,
        } => commands::capacity_pool::run(api_key, endpoint, operation, args).await?,
        momento_cli_opts::Subcommand::Database {
            api_key,
            endpoint,
            operation,
        } => commands::database::run(api_key, endpoint, operation, args).await?,
        momento_cli_opts::Subcommand::ObjectStorePool {
            api_key,
            endpoint,
            operation,
        } => commands::object_store_pool::run(api_key, endpoint, operation, args).await?,
        momento_cli_opts::Subcommand::ObjectStore {
            api_key,
            endpoint,
            operation,
        } => commands::object_store::run(api_key, endpoint, operation, args).await?,
        momento_cli_opts::Subcommand::Object {
            api_key,
            endpoint,
            operation,
        } => commands::object::run(api_key, endpoint, operation, args).await?,
    }
    Ok(())
}

impl From<MomentoError> for CliError {
    fn from(val: MomentoError) -> Self {
        CliError::new(match &val.inner_error {
            None => format!("{} (SDK {:?})", val.message, val.error_code),
            Some(error_source) => format!(
                "{} (SDK {:?} from: {}{})",
                val.message,
                val.error_code,
                error_source,
                val.details()
                    .map(|details| format!(": {}", details.message))
                    .unwrap_or_default()
            ),
        })
        .with_details(format!("{val:#?}"))
    }
}

#[tokio::main]
async fn main() {
    let args = momento_cli_opts::Momento::parse();

    let log_level = if args.verbose {
        LevelFilter::Debug
    } else {
        LevelFilter::Error
    }
    .as_str();

    panic::set_hook(Box::new(move |info| {
        error!("{}", info);
    }));

    env_logger::Builder::from_env(
        Env::default()
            .default_filter_or(log_level)
            .default_write_style_or("always"),
    )
    .init();

    if let Err(e) = run_momento_command(args).await {
        warn!("{e:#?}"); // only in verbose mode (error!() would always output)
        console_info!("{e}");
        exit(1)
    }
}
