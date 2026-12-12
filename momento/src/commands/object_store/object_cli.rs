use super::utils::build_object_url;
use crate::error::CliError;
use crate::utils::console::console_info;
use crate::utils::http::{call_momento_http_api_bytes, MomentoHttpData};

use http::Method;
use reqwest::header::{HeaderMap, HeaderName, HeaderValue, CONTENT_TYPE};
use std::io::{Read, Write};
use std::path::PathBuf;

/// Where `put-object` reads the object's contents from.
pub enum ObjectSource {
    Value(String),
    File(PathBuf),
}

impl ObjectSource {
    fn read(self) -> Result<Vec<u8>, CliError> {
        match self {
            ObjectSource::Value(value) => Ok(value.into_bytes()),
            ObjectSource::File(path) if path.as_os_str() == "-" => {
                let mut contents = Vec::new();
                std::io::stdin()
                    .read_to_end(&mut contents)
                    .map_err(|e| CliError::new(format!("Couldn't read stdin: {e}")))?;
                Ok(contents)
            }
            ObjectSource::File(path) => std::fs::read(&path)
                .map_err(|e| CliError::new(format!("Couldn't read {}: {e}", path.display()))),
        }
    }
}

fn header(name: &str, value: &str) -> Result<(HeaderName, HeaderValue), CliError> {
    let header_name = HeaderName::try_from(name)
        .map_err(|e| CliError::new(format!("'{name}' can't be sent as a header name: {e}")))?;
    let header_value = HeaderValue::try_from(value)
        .map_err(|e| CliError::new(format!("'{value}' can't be sent as a header value: {e}")))?;
    Ok((header_name, header_value))
}

/// Request headers for the object's content type, `mo-persistence`, `mo-meta-*` metadata and `mo-tag-*` tags.
fn put_headers(
    content_type: Option<String>,
    ephemeral: bool,
    metadata: Vec<(String, String)>,
    tags: Vec<(String, String)>,
) -> Result<HeaderMap, CliError> {
    let mut headers = HeaderMap::new();
    // Without the header, the server stores the object durably.
    if ephemeral {
        headers.insert("mo-persistence", HeaderValue::from_static("ephemeral"));
    }
    if let Some(content_type) = content_type {
        let (_, value) = header(CONTENT_TYPE.as_str(), &content_type)?;
        headers.insert(CONTENT_TYPE, value);
    }
    for (prefix, entries) in [("mo-meta-", metadata), ("mo-tag-", tags)] {
        for (key, value) in entries {
            let (name, value) = header(&format!("{prefix}{key}"), &value)?;
            headers.insert(name, value);
        }
    }
    Ok(headers)
}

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
        build_object_url(&api_endpoint, &store_name, &key, ttl_seconds),
        auth_token,
        Some(headers),
        Some(MomentoHttpData::Bytes(contents)),
    )
    .await?;
    console_info!("Stored {size} bytes under key {key} in object store {store_name}");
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
        build_object_url(&api_endpoint, &store_name, &key, None),
        auth_token,
        Some(headers),
        None,
    )
    .await?;
    match output {
        Some(path) => {
            std::fs::write(&path, &contents)
                .map_err(|e| CliError::new(format!("Couldn't write {}: {e}", path.display())))?;
            console_info!("Wrote {} bytes to {}", contents.len(), path.display());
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
        build_object_url(&api_endpoint, &store_name, &key, None),
        auth_token,
        None,
        None,
    )
    .await?;
    console_info!("Deleted key {key} from object store {store_name}");
    Ok(())
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn test_put_headers() {
        let headers = put_headers(
            Some("application/json".to_string()),
            true,
            vec![("author".to_string(), "momento".to_string())],
            vec![("env".to_string(), "prod".to_string())],
        )
        .expect("headers to be valid");
        assert_eq!(headers.len(), 4);
        assert_eq!(headers[CONTENT_TYPE], "application/json");
        assert_eq!(headers["mo-persistence"], "ephemeral");
        assert_eq!(headers["mo-meta-author"], "momento");
        assert_eq!(headers["mo-tag-env"], "prod");
    }

    #[test]
    fn test_put_headers_omits_persistence_when_durable() {
        let headers = put_headers(None, false, vec![], vec![]).expect("headers to be valid");
        assert!(headers.is_empty());
    }

    #[test]
    fn test_put_headers_rejects_invalid_header_name() {
        assert!(put_headers(
            None,
            false,
            vec![("bad key".to_string(), "v".to_string())],
            vec![]
        )
        .is_err());
    }
}
