use super::utils::{build_request_url, put_headers, ObjectSource};
use crate::error::CliError;
use crate::utils::{
    console::console_data,
    http::{call_momento_http_api_bytes, MomentoHttpData},
};

use http::Method;
use reqwest::header::{HeaderMap, HeaderValue};
use std::io::Write;
use std::path::PathBuf;

#[allow(clippy::too_many_arguments)]
pub async fn put_object(
    api_endpoint: String,
    auth_token: String,
    store_name: String,
    key: String,
    source: ObjectSource,
    ttl_seconds: Option<u64>,
    ephemeral: bool,
    content_type: Option<String>,
    metadata: Vec<(String, String)>,
    tags: Vec<(String, String)>,
) -> Result<(), CliError> {
    let headers = put_headers(content_type, ephemeral, metadata, tags)?;
    let contents = source.read()?;
    let size = contents.len();
    call_momento_http_api_bytes(
        Method::PUT,
        build_request_url(&api_endpoint, &store_name, &key, ttl_seconds)?,
        auth_token,
        Some(headers),
        Some(MomentoHttpData::Bytes(contents)),
    )
    .await?;
    console_data!("Stored {size} bytes under key {key} in object store {store_name}");
    Ok(())
}

pub async fn get_object(
    api_endpoint: String,
    auth_token: String,
    store_name: String,
    key: String,
    output: Option<PathBuf>,
    consistent_read: bool,
) -> Result<(), CliError> {
    let mut headers = HeaderMap::new();
    if consistent_read {
        headers.insert("read-concern", HeaderValue::from_static("consistent"));
    }
    let contents = call_momento_http_api_bytes(
        Method::GET,
        build_request_url(&api_endpoint, &store_name, &key, None)?,
        auth_token,
        Some(headers),
        None,
    )
    .await?;
    match output {
        Some(path) => {
            std::fs::write(&path, &contents)
                .map_err(|e| CliError::new(format!("Couldn't write {}: {e}", path.display())))?;
            console_data!("Wrote {} bytes to {}", contents.len(), path.display());
        }
        None => {
            // Raw bytes, not `console_data!`: the object may not be UTF-8,
            // and a trailing newline would change its contents.
            let mut stdout = std::io::stdout().lock();
            stdout
                .write_all(&contents)
                .and_then(|()| stdout.flush())
                .map_err(|e| CliError::new(format!("Couldn't write to stdout: {e}")))?;
        }
    }
    Ok(())
}

pub async fn delete_object(
    api_endpoint: String,
    auth_token: String,
    store_name: String,
    key: String,
) -> Result<(), CliError> {
    call_momento_http_api_bytes(
        Method::DELETE,
        build_request_url(&api_endpoint, &store_name, &key, None)?,
        auth_token,
        None,
        None,
    )
    .await?;
    console_data!("Deleted key {key} from object store {store_name}");
    Ok(())
}
