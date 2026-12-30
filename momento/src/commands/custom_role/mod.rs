mod display;
mod role_cli;
pub mod utils;

use crate::error::CliError;
use crate::utils::user::{determine_mga_endpoint, get_creds_for_profile};

use role_cli::*;
use utils::determine_role_selector;

pub async fn run(
    api_key: Option<String>,
    operation: momento_cli_opts::CustomRoleCommand,
    args: momento_cli_opts::Momento,
) -> Result<(), CliError> {
    let creds = get_creds_for_profile(&args.profile).await?;
    let credential_provider = creds.override_and_authenticate(api_key, None)?;

    let mga_endpoint = determine_mga_endpoint(Some(credential_provider.cache_http_endpoint()));
    let auth_token = credential_provider.auth_token().to_string();

    match operation {
        momento_cli_opts::CustomRoleCommand::Create {
            name,
            description,
            permission_set,
        } => create_role(mga_endpoint, auth_token, name, description, permission_set).await?,
        momento_cli_opts::CustomRoleCommand::Describe { id, name } => {
            let selector = determine_role_selector(id, name)?;
            describe_role(mga_endpoint, auth_token, selector).await?
        }
        momento_cli_opts::CustomRoleCommand::Update {
            id,
            name,
            new_name,
            description,
            permission_set,
        } => {
            let selector = determine_role_selector(id, name)?;
            update_role(
                mga_endpoint,
                auth_token,
                selector,
                new_name,
                description,
                permission_set,
            )
            .await?
        }
        momento_cli_opts::CustomRoleCommand::Delete { id, name } => {
            let selector = determine_role_selector(id, name)?;
            delete_role(mga_endpoint, auth_token, selector).await?
        }
        momento_cli_opts::CustomRoleCommand::List { limit, all } => {
            list_roles(mga_endpoint, auth_token, limit, all).await?
        }
    }
    Ok(())
}
