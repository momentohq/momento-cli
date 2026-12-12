mod object_cli;
mod utils;

use crate::error::CliError;
use crate::utils::user::get_creds_for_profile;

use object_cli::{delete_object, get_object, put_object};
use utils::ObjectSource;

pub async fn run(
    api_key: Option<String>,
    endpoint: Option<String>,
    operation: momento_cli_opts::ObjectCommand,
    args: momento_cli_opts::Momento,
) -> Result<(), CliError> {
    let creds = get_creds_for_profile(&args.profile).await?;
    let credential_provider = creds.override_and_authenticate(api_key, endpoint)?;

    let api_endpoint = credential_provider.cache_http_endpoint().to_string();
    let auth_token = credential_provider.auth_token().to_string();

    match operation {
        momento_cli_opts::ObjectCommand::Put {
            store_name,
            key,
            key_option,
            value,
            file,
            ttl_seconds,
            ephemeral,
            content_type,
            metadata,
            tags,
        } => {
            let key = key
                .or(key_option)
                .expect("The argument group guarantees exactly 1 of these");
            let source = match (value, file) {
                (Some(value), None) => ObjectSource::Value(value),
                (None, Some(file)) => ObjectSource::File(file),
                _ => unreachable!("The argument group guarantees exactly 1 of these"),
            };
            put_object(
                api_endpoint,
                auth_token,
                store_name,
                key,
                source,
                ttl_seconds,
                ephemeral,
                content_type,
                metadata,
                tags,
            )
            .await?
        }
        momento_cli_opts::ObjectCommand::Get {
            store_name,
            key,
            key_option,
            output,
            consistent_read,
        } => {
            let key = key
                .or(key_option)
                .expect("The argument group guarantees exactly 1 of these");
            get_object(
                api_endpoint,
                auth_token,
                store_name,
                key,
                output,
                consistent_read,
            )
            .await?
        }
        momento_cli_opts::ObjectCommand::Delete {
            store_name,
            key,
            key_option,
        } => {
            let key = key
                .or(key_option)
                .expect("The argument group guarantees exactly 1 of these");
            delete_object(api_endpoint, auth_token, store_name, key).await?
        }
    }
    Ok(())
}
