use crate::error::CliError;
use crate::utils::http::{call_momento_http_api_raw, encode_path_segment, MomentoHttpData};

use momento::functions::{
    CurrentFunctionVersion, FunctionMetricsConfig, FunctionMetricsConfigChange, WasmSource,
};

use form_urlencoded;
use http::{method::InvalidMethod, Method};
use reqwest::header::{HeaderMap, HeaderName, HeaderValue, InvalidHeaderName, InvalidHeaderValue};
use std::collections::HashMap;
use std::fs;
use std::str::FromStr; // to use HeaderName::from_str

/// put-function
pub fn read_wasm_file(wasm_file: String) -> Result<Vec<u8>, CliError> {
    let binary = fs::read(wasm_file).map_err(Into::<CliError>::into)?;
    if binary.is_empty() {
        return Err(CliError::new(
            "Must provide a .wasm file compiled with wasm32-wasip2 to upload using the --wasm-file flag",
        ));
    }
    Ok(binary)
}

pub fn determine_wasm_source(
    wasm_file: Option<String>,
    id_uploaded_wasm: Option<String>,
    version_uploaded_wasm: Option<u32>,
) -> Result<WasmSource, CliError> {
    match (wasm_file, id_uploaded_wasm, version_uploaded_wasm) {
    (Some(wasm_file), None, None) => Ok(WasmSource::Inline(read_wasm_file(wasm_file)?)),
    (None, Some(id_uploaded_wasm), Some(version_uploaded_wasm)) => Ok(WasmSource::Reference {
      wasm_id: id_uploaded_wasm,
      version: version_uploaded_wasm,
    }),
    _ => Err(CliError::new(
        "Must provide a .wasm file compiled with wasm32-wasip2 to upload using the --wasm-file flag or a previously uploaded Wasm using the --id-uploaded-wasm and --version-uploaded-wasm flags",
    )),
    }
}

/// put-function-config
pub fn determine_current_function_version(
    pin_version: Option<u32>,
    use_latest_version: bool,
) -> Option<CurrentFunctionVersion> {
    if use_latest_version {
        Some(CurrentFunctionVersion::Latest)
    } else {
        pin_version.map(CurrentFunctionVersion::Pinned)
    }
}

/// put-function / put-function-config
///
/// Resolves the mutually-exclusive metrics flags into a change to apply to the function's
/// metrics configuration, or `None` when no metrics flag was provided (leave it unchanged).
/// The flags are mutually exclusive at the CLI layer, so at most one is set here.
pub fn determine_function_metrics_config_change(
    metrics_iam_role: Option<String>,
    disable_metrics: bool,
    remove_metrics_config: bool,
) -> Option<FunctionMetricsConfigChange> {
    if remove_metrics_config {
        Some(FunctionMetricsConfigChange::Remove)
    } else if disable_metrics {
        Some(FunctionMetricsConfigChange::Set(
            FunctionMetricsConfig::Disabled,
        ))
    } else {
        metrics_iam_role
            .map(|role| FunctionMetricsConfigChange::Set(FunctionMetricsConfig::enabled(role)))
    }
}

/// Renders a function's resolved metrics configuration for display.
pub fn format_metrics_config(metrics_config: Option<&FunctionMetricsConfig>) -> String {
    match metrics_config {
        None => "none (follows account-wide default)".to_string(),
        Some(FunctionMetricsConfig::Disabled) => "disabled".to_string(),
        Some(FunctionMetricsConfig::Enabled { customer_iam_role }) => {
            format!("enabled (IAM role: {customer_iam_role})")
        }
    }
}

/// invoke-function
pub struct InvocationOptions {
    pub data: Option<String>,
    pub headers: Option<String>,
    pub path: Option<String>,
}

pub fn build_invocation_headers(headers_str: &str) -> Result<HeaderMap, CliError> {
    if headers_str.is_empty() {
        return Ok(HeaderMap::new());
    }
    let headers_map = match serde_json::from_str::<HashMap<String, String>>(headers_str) {
        Ok(map) => map,
        Err(e) => {
            return Err(
                CliError::new(format!("Header {:?}: {e}", e.classify())).with_details(format!(
                    "serde_json {:?} error while deserializing headers: {e:#?}",
                    e.classify()
                )),
            )
        }
    };
    let mut headers = HeaderMap::with_capacity(headers_map.len());
    for (key, value) in headers_map.iter() {
        let lower_key = key.to_lowercase();
        if lower_key == "authorization" {
            return Err(CliError::new(
                "To use a specific Momento API key, please specify --profile or --api-key, not an authorization header",
            ));
        }
        if headers.contains_key(&lower_key) {
            // HashMap already case-sensitively ignored duplicate keys,
            // so here, we case-insensitively ignore duplicate keys
            continue;
        }
        headers.append(
            HeaderName::from_str(&lower_key)?,
            HeaderValue::from_str(value)?,
        );
    }
    Ok(headers)
}

pub fn build_invocation_path(
    cache_name: String,
    function_name: String,
    path: Option<String>,
) -> Result<String, CliError> {
    let cache_name = encode_path_segment(&cache_name)?;
    let function_name = encode_path_segment(&function_name)?;
    // `path` is left as given, since it may contain several segments and a query string
    let path = match path {
        None => format!("{cache_name}/{function_name}"),
        Some(path) => {
            let query_string = path.split_once('?').unwrap_or_default().1;
            if form_urlencoded::parse(query_string.as_bytes()).any(|(key, _)| key == "token") {
                return Err(CliError::new(
                    "To use a specific Momento API key, please specify --profile or --api-key, not the 'token' query parameter",
                ));
            }
            format!(
                "{cache_name}/{function_name}/{}",
                path.trim_start_matches("/")
            )
        }
    };
    Ok(path)
}

pub async fn call_function_api(
    method: Method,
    endpoint: String,
    auth_token: String,
    full_path: String,
    headers: reqwest::header::HeaderMap,
    data: String,
) -> Result<String, CliError> {
    call_momento_http_api_raw(
        method,
        format!("{endpoint}/functions/{full_path}"),
        auth_token,
        Some(headers),
        Some(MomentoHttpData::String(data)),
    )
    .await
}

impl From<InvalidMethod> for CliError {
    fn from(e: InvalidMethod) -> Self {
        CliError::new(format!("Invalid HTTP method: {e}"))
    }
}

impl From<InvalidHeaderName> for CliError {
    fn from(e: InvalidHeaderName) -> Self {
        CliError::new(format!("Header Name: {e}"))
            .with_details(format!("reqwest {e:#?} error while parsing headers: {e}"))
    }
}

impl From<InvalidHeaderValue> for CliError {
    fn from(e: InvalidHeaderValue) -> Self {
        CliError::new(format!("Header Value: {e}"))
            .with_details(format!("reqwest {e:#?} error while parsing headers: {e}"))
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn test_build_invocation_path_encodes_names() {
        assert_eq!(
            build_invocation_path("my/cache".to_string(), "my?function".to_string(), None)
                .expect("should be valid path"),
            "my%2Fcache/my%3Ffunction"
        );
    }

    #[test]
    fn test_build_invocation_path_preserves_custom_path() {
        assert_eq!(
            build_invocation_path(
                "my/cache".to_string(),
                "my-function".to_string(),
                Some("/my/path?someKey=someValue".to_string())
            )
            .expect("should be valid path"),
            "my%2Fcache/my-function/my/path?someKey=someValue"
        );
    }
}
