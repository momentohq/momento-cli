use crate::error::CliError;

use reqwest::header::{HeaderMap, HeaderName, HeaderValue, CONTENT_TYPE};
use std::io::Read;
use std::path::PathBuf;

/// Where `put` reads the object's contents from.
pub enum ObjectSource {
    Value(String),
    /// A path, or `-` for stdin.
    File(PathBuf),
}

impl ObjectSource {
    pub fn read(self) -> Result<Vec<u8>, CliError> {
        match self {
            ObjectSource::Value(value) => Ok(value.into_bytes()),
            ObjectSource::File(path) if path.as_os_str() == "-" => {
                let mut contents = Vec::new();
                std::io::stdin()
                    .lock()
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
pub fn put_headers(
    content_type: Option<String>,
    ephemeral: bool,
    metadata: Vec<(String, String)>,
    tags: Vec<(String, String)>,
) -> Result<HeaderMap, CliError> {
    if content_type.is_some()
        && metadata
            .iter()
            .any(|(key, _)| key.eq_ignore_ascii_case(CONTENT_TYPE.as_str()))
    {
        return Err(CliError::new(
            "Content type was given both as --content-type \
             and as 'mo-meta-content-type'; use only one",
        ));
    }
    let mut headers = HeaderMap::new();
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

/// Percent-encodes everything but RFC 3986 unreserved characters, slashes included,
/// so the store name and key each arrive as one path segment, exactly as given.
fn encode_path_segment(segment: &str) -> String {
    segment
        .bytes()
        .map(|byte| match byte {
            b'A'..=b'Z' | b'a'..=b'z' | b'0'..=b'9' | b'-' | b'.' | b'_' | b'~' => {
                (byte as char).to_string()
            }
            _ => format!("%{byte:02X}"),
        })
        .collect()
}

pub fn build_request_url(
    endpoint: &str,
    store_name: &str,
    key: &str,
    ttl_seconds: Option<u64>,
) -> String {
    let url = format!(
        "{endpoint}/v2/objectstore/{}/{}",
        encode_path_segment(store_name),
        encode_path_segment(key),
    );
    match ttl_seconds {
        None => url,
        Some(ttl_seconds) => format!("{url}?ttl_seconds={ttl_seconds}"),
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    // Headers //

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

    #[test]
    fn test_put_headers_rejects_content_type_conflict() {
        let metadata = vec![("Content-Type".to_string(), "text/plain".to_string())];
        assert!(put_headers(
            Some("application/json".to_string()),
            false,
            metadata.clone(),
            vec![]
        )
        .is_err());

        let headers = put_headers(None, false, metadata, vec![]).expect("headers to be valid");
        assert_eq!(headers["mo-meta-content-type"], "text/plain");
    }

    // Building URL //

    #[test]
    fn test_build_request_url() {
        assert_eq!(
            build_request_url("https://api.example.com", "my-store", "my-key", None),
            "https://api.example.com/v2/objectstore/my-store/my-key"
        );
    }

    #[test]
    fn test_build_request_url_with_ttl() {
        assert_eq!(
            build_request_url("https://api.example.com", "my-store", "my-key", Some(60)),
            "https://api.example.com/v2/objectstore/my-store/my-key?ttl_seconds=60"
        );
    }

    #[test]
    fn test_build_request_url_encodes_key() {
        assert_eq!(
            build_request_url("https://api.example.com", "my-store", "a/../b c?d#e%", None),
            "https://api.example.com/v2/objectstore/my-store/a%2F..%2Fb%20c%3Fd%23e%25"
        );
    }

    #[test]
    fn test_build_request_url_encodes_non_ascii_key() {
        assert_eq!(
            build_request_url("https://api.example.com", "my-store", "café", None),
            "https://api.example.com/v2/objectstore/my-store/caf%C3%A9"
        );
    }
}
