mod function_cli;
mod utils;

use crate::{
    error::CliError,
    utils::client::get_function_client,
    utils::user::{determine_cache_name, get_creds_for_profile},
};

use function_cli::*;
use utils::{
    determine_current_function_version, determine_function_metrics_config_change,
    determine_wasm_source, InvocationOptions,
};

pub async fn run(
    api_key: Option<String>,
    endpoint: Option<String>,
    operation: momento_cli_opts::FunctionCommand,
    args: momento_cli_opts::Momento,
) -> Result<(), CliError> {
    let creds = get_creds_for_profile(&args.profile).await?;
    let credential_provider = creds.override_and_authenticate(api_key, endpoint)?;

    let api_endpoint = credential_provider.cache_http_endpoint().to_string();
    let auth_token = credential_provider.auth_token().to_string();
    let client = get_function_client(credential_provider).await?;

    match operation {
        momento_cli_opts::FunctionCommand::PutFunction {
            cache_name,
            name,
            wasm_file,
            id_uploaded_wasm,
            version_uploaded_wasm,
            description,
            environment_variables,
            metrics_iam_role,
            disable_metrics,
            remove_metrics_config,
        } => {
            let cache_name =
                determine_cache_name(&args.profile, "--cache-name", cache_name, None).await?;
            let wasm_source =
                determine_wasm_source(wasm_file, id_uploaded_wasm, version_uploaded_wasm)?;
            let metrics_change = determine_function_metrics_config_change(
                metrics_iam_role,
                disable_metrics,
                remove_metrics_config,
            );
            put_function(
                client,
                cache_name,
                name,
                wasm_source,
                description,
                environment_variables,
                metrics_change,
            )
            .await?
        }
        momento_cli_opts::FunctionCommand::PutFunctionConfig {
            cache_name,
            function_name,
            function_id,
            pin_version,
            use_latest_version,
            metrics_iam_role,
            disable_metrics,
            remove_metrics_config,
        } => {
            let cache_name =
                determine_cache_name(&args.profile, "--cache-name", cache_name, None).await?;
            let new_version = determine_current_function_version(pin_version, use_latest_version);
            let metrics_change = determine_function_metrics_config_change(
                metrics_iam_role,
                disable_metrics,
                remove_metrics_config,
            );
            put_function_config(
                client,
                cache_name,
                function_name,
                function_id,
                new_version,
                metrics_change,
            )
            .await?
        }
        momento_cli_opts::FunctionCommand::PutWasm {
            name,
            wasm_file,
            description,
        } => put_wasm(client, name, wasm_file, description).await?,
        momento_cli_opts::FunctionCommand::InvokeFunction {
            cache_name,
            name,
            method,
            data,
            headers,
            path,
        } => {
            let cache_name =
                determine_cache_name(&args.profile, "--cache-name", cache_name, None).await?;
            invoke_function(
                api_endpoint,
                auth_token,
                cache_name,
                name,
                method,
                InvocationOptions {
                    data,
                    headers,
                    path,
                },
            )
            .await?
        }
        momento_cli_opts::FunctionCommand::ListFunctions { cache_name } => {
            let cache_name =
                determine_cache_name(&args.profile, "--cache-name", cache_name, None).await?;
            list_functions(client, cache_name).await?
        }
        momento_cli_opts::FunctionCommand::ListFunctionVersions { function_id } => {
            list_function_versions(client, function_id).await?
        }
        momento_cli_opts::FunctionCommand::ListWasms {} => list_wasms(client).await?,
    }
    Ok(())
}
