mod display;
mod object_cli;
mod store_cli;
mod utils;

use crate::error::CliError;
use crate::utils::user::get_creds_for_profile;
use momento_cli_opts::object_store::S3_PERSISTENCE_UPDATE_ARGS_TEXT;

use object_cli::{delete_object, get_object, put_object, ObjectSource};
use store_cli::*;
use utils::{determine_persistence_create, determine_persistence_update};

pub async fn run(
    api_key: Option<String>,
    endpoint: Option<String>,
    operation: momento_cli_opts::ObjectStoreCommand,
    args: momento_cli_opts::Momento,
) -> Result<(), CliError> {
    let creds = get_creds_for_profile(&args.profile).await?;
    let credential_provider = creds.override_and_authenticate(api_key, endpoint)?;

    let api_endpoint = credential_provider.cache_http_endpoint().to_string();
    let auth_token = credential_provider.auth_token().to_string();

    match operation {
        momento_cli_opts::ObjectStoreCommand::Create {
            pool_name,
            name,
            cache_ttl_millis,
            s3_bucket,
            s3_region,
            s3_prefix,
            s3_role_arn,
            disable_persistence,
        } => {
            let persistence = determine_persistence_create(
                s3_bucket,
                s3_region,
                s3_prefix,
                s3_role_arn,
                disable_persistence,
            )?;
            create_store(
                api_endpoint,
                auth_token,
                pool_name,
                name,
                cache_ttl_millis,
                persistence,
            )
            .await?
        }
        momento_cli_opts::ObjectStoreCommand::Describe { name } => {
            describe_store(api_endpoint, auth_token, name).await?
        }
        momento_cli_opts::ObjectStoreCommand::Update {
            name,
            cache_ttl_millis,
            s3_bucket,
            s3_region,
            s3_prefix,
            remove_s3_prefix,
            s3_role_arn,
            remove_s3_role_arn,
            disable_persistence,
        } => {
            if cache_ttl_millis.is_none()
                && s3_bucket.is_none()
                && s3_region.is_none()
                && s3_prefix.is_none()
                && !remove_s3_prefix
                && s3_role_arn.is_none()
                && !remove_s3_role_arn
                && !disable_persistence
            {
                return Err(CliError::new(format!(
                    "Missing argument(s).\
                     \n\n\n    You must update your object store's persistence:\
                     \n\n  S3 persistence (one or more of the following):\n{S3_PERSISTENCE_UPDATE_ARGS_TEXT}\
                     \n\n  No persistence:\n--disable-persistence\
                     \n\n\n    And/or update your object store's cache TTL:\
                     \n\n--cache-ttl-millis",
                )));
            }
            let existing_store =
                fetch_store(api_endpoint.clone(), auth_token.clone(), name.clone()).await?;
            let persistence_update = determine_persistence_update(
                s3_bucket,
                s3_region,
                s3_prefix,
                remove_s3_prefix,
                s3_role_arn,
                remove_s3_role_arn,
                disable_persistence,
                existing_store.persistence,
            )?;
            update_store(
                api_endpoint,
                auth_token,
                name,
                cache_ttl_millis,
                persistence_update,
            )
            .await?
        }
        momento_cli_opts::ObjectStoreCommand::Delete { name } => {
            delete_store(api_endpoint, auth_token, name).await?
        }
        momento_cli_opts::ObjectStoreCommand::List {} => {
            list_stores(api_endpoint, auth_token).await?
        }
        momento_cli_opts::ObjectStoreCommand::PutObject {
            name,
            key,
            value,
            file,
            ttl_seconds,
            ephemeral,
            content_type,
            metadata,
            tags,
        } => {
            let source = match (value, file) {
                (Some(value), None) => ObjectSource::Value(value),
                (None, Some(file)) => ObjectSource::File(file),
                _ => unreachable!("The argument group guarantees exactly 1 of these"),
            };
            put_object(
                api_endpoint,
                auth_token,
                name,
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
        momento_cli_opts::ObjectStoreCommand::GetObject {
            name,
            key,
            output,
            consistent_read,
        } => get_object(api_endpoint, auth_token, name, key, output, consistent_read).await?,
        momento_cli_opts::ObjectStoreCommand::DeleteObject { name, key } => {
            delete_object(api_endpoint, auth_token, name, key).await?
        }
    }
    Ok(())
}
