mod decode;
mod display;
mod key_cli;
mod permission_protos;
mod utils;

use crate::commands::custom_role::utils::{determine_role, determine_role_selector};
use crate::config::Credentials;
use crate::error::CliError;
use crate::utils::user::{determine_mga_endpoint, get_creds_for_profile};

use key_cli::*;
use utils::determine_expiry;

pub async fn run(
    api_key: Option<String>,
    operation: momento_cli_opts::ApiKeyCommand,
    args: momento_cli_opts::Momento,
    now: u64,
) -> Result<(), CliError> {
    match operation {
        momento_cli_opts::ApiKeyCommand::AuthenticatedSubcommand(operation) => {
            let creds = get_creds_for_profile(&args.profile).await?;
            let credential_provider = creds.override_and_authenticate(api_key, None)?;

            let mga_endpoint =
                determine_mga_endpoint(Some(credential_provider.cache_http_endpoint()));
            let auth_token = credential_provider.auth_token().to_string();

            match operation {
                momento_cli_opts::AuthenticatedApiKeyCommand::Create {
                    description,
                    role_name,
                    role_id,
                    expires_at_epoch_seconds,
                    expires_in,
                    expires_on,
                    exclude_refresh_token,
                } => {
                    let role_selector = determine_role_selector(role_id, role_name)?;
                    let role = determine_role(
                        mga_endpoint.clone(),
                        auth_token.clone(),
                        &role_selector,
                        true,
                    )
                    .await?;
                    let expiry =
                        determine_expiry(expires_at_epoch_seconds, expires_in, expires_on, now)?;

                    create_key(
                        mga_endpoint,
                        auth_token,
                        description,
                        role.id,
                        expiry,
                        exclude_refresh_token,
                    )
                    .await?
                }
                momento_cli_opts::AuthenticatedApiKeyCommand::Describe { id } => {
                    describe_key(mga_endpoint, auth_token, id).await?
                }
                momento_cli_opts::AuthenticatedApiKeyCommand::Revoke { id } => {
                    revoke_key(mga_endpoint, auth_token, id).await?
                }
                momento_cli_opts::AuthenticatedApiKeyCommand::List { limit } => {
                    list_keys(mga_endpoint, auth_token, limit).await?
                }
            }
        }
        momento_cli_opts::ApiKeyCommand::Decode { api_key } => decode_key(api_key)?,
        momento_cli_opts::ApiKeyCommand::Refresh {
            refresh_token,
            expires_at_epoch_seconds,
            expires_in,
            expires_on,
        } => {
            // Determine endpoint from --api-key override or --profile
            let api_endpoint = match api_key
                .and_then(|api_key| Credentials::DisposableToken(api_key).get_api_endpoint())
            {
                Some(api_endpoint) => Some(api_endpoint),
                None => get_creds_for_profile(&args.profile)
                    .await
                    .ok()
                    .and_then(|creds| creds.get_api_endpoint()),
            };
            let mga_endpoint = determine_mga_endpoint(api_endpoint.as_deref());

            let expiry = determine_expiry(expires_at_epoch_seconds, expires_in, expires_on, now)?;

            refresh_key(mga_endpoint, refresh_token, expiry).await?
        }
    }
    Ok(())
}
