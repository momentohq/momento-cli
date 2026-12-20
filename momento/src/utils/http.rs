use crate::error::CliError;

use http::Method;
use log::{info, warn};
use reqwest;
use serde::{de::DeserializeOwned, Deserialize, Serialize};
use std::fmt::Debug;

pub enum MomentoHttpData {
    Json(serde_json::Value),
    String(String),
    Bytes(Vec<u8>),
}

#[derive(Deserialize)]
struct MomentoHttpError {
    pub detail: Option<String>,
    pub message: Option<String>,
}

pub enum MomentoHttpResponse<T> {
    Parsed(T),
    Unparseable(String),
}

/// Percent-encodes everything but RFC 3986 unreserved characters, slashes included,
/// so a name or key arrives as one path segment, exactly as given.
///
/// Rejects `.` and `..`: reqwest resolves them even when encoded,
/// which would send the request to a different resource.
pub fn encode_path_segment(segment: &str) -> Result<String, CliError> {
    if matches!(segment, "." | "..") {
        return Err(CliError::new(format!(
            "'{segment}' can't be used as a name or key via the Momento CLI"
        )));
    }
    Ok(segment
        .bytes()
        .map(|byte| match byte {
            b'A'..=b'Z' | b'a'..=b'z' | b'0'..=b'9' | b'-' | b'.' | b'_' | b'~' => {
                (byte as char).to_string()
            }
            _ => format!("%{byte:02X}"),
        })
        .collect())
}

/// Sends the request, turning a non-success status into a `CliError`.
async fn send_request(
    method: Method,
    request_url: String,
    auth_token: String,
    headers: Option<reqwest::header::HeaderMap>,
    data: Option<MomentoHttpData>,
) -> Result<reqwest::Response, CliError> {
    let req_client = reqwest::Client::builder().build()?;
    let request_builder = req_client
        .request(method.clone(), &request_url)
        .header("authorization", &auth_token);
    let request_builder = match data {
        None => request_builder,
        Some(MomentoHttpData::Json(data)) => request_builder
            .body(data.to_string())
            .header("content-type", "application/json"),
        Some(MomentoHttpData::String(data)) => request_builder.body(data),
        Some(MomentoHttpData::Bytes(data)) => request_builder.body(data),
    };
    let request_builder = match headers {
        None => request_builder,
        Some(mut headers) => {
            if headers.remove("authorization").is_some() {
                warn!("Removed authorization header; must be specified via --profile or --api-key");
            }
            request_builder.headers(headers)
        }
    };

    let response = request_builder.send().await?;
    let status = response.status();

    info!(
        "Headers sent back from {method} {request_url}:\n{:#?}",
        response.headers()
    );

    if status.is_success() {
        Ok(response)
    } else {
        let error_text = response.text().await?;
        Err(CliError::new(if error_text.is_empty() {
            format!("{status}")
        } else {
            let error_message = match serde_json::from_str::<MomentoHttpError>(error_text.as_str())
            {
                Ok(error) => error
                    .detail
                    .unwrap_or(error.message.unwrap_or(error_text.clone())),
                Err(_) => error_text.clone(),
            };
            format!("{status}: {error_message}")
        })
        .with_details(error_text)
        .with_http_status(status))
    }
}

async fn call_api(
    method: Method,
    request_url: String,
    auth_token: String,
    headers: Option<reqwest::header::HeaderMap>,
    data: Option<MomentoHttpData>,
) -> Result<String, CliError> {
    let response = send_request(method, request_url, auth_token, headers, data).await?;
    Ok(response.text().await?)
}

pub async fn call_momento_http_api_raw(
    method: Method,
    request_url: String,
    auth_token: String,
    headers: Option<reqwest::header::HeaderMap>,
    data: Option<MomentoHttpData>,
) -> Result<String, CliError> {
    let response_text = call_api(
        method.clone(),
        request_url.clone(),
        auth_token,
        headers,
        data,
    )
    .await?;
    info!("Response sent back from {method} {request_url}:\n{response_text}");
    Ok(response_text)
}

/// For APIs whose response body is arbitrary bytes rather than text or JSON.
pub async fn call_momento_http_api_bytes(
    method: Method,
    request_url: String,
    auth_token: String,
    headers: Option<reqwest::header::HeaderMap>,
    data: Option<MomentoHttpData>,
) -> Result<Vec<u8>, CliError> {
    let response = send_request(
        method.clone(),
        request_url.clone(),
        auth_token,
        headers,
        data,
    )
    .await?;
    let bytes = response.bytes().await?;
    info!(
        "Response sent back from {method} {request_url}: {} bytes",
        bytes.len()
    );
    Ok(bytes.to_vec())
}

pub async fn call_momento_http_api<T: DeserializeOwned + Debug + Serialize>(
    method: Method,
    request_url: String,
    auth_token: String,
    headers: Option<reqwest::header::HeaderMap>,
    data: Option<MomentoHttpData>,
) -> Result<MomentoHttpResponse<T>, CliError> {
    let response_text = call_api(
        method.clone(),
        request_url.clone(),
        auth_token,
        headers,
        data,
    )
    .await?;
    match serde_json::from_str::<T>(response_text.as_str()) {
        Ok(response) => {
            info!(
                "Response sent back from {method} {request_url}:\n{}",
                serde_json::to_string_pretty::<T>(&response).unwrap_or(response_text)
            );
            Ok(MomentoHttpResponse::Parsed(response))
        }
        Err(err) => {
            warn!(
                "Can't parse response from {method} {request_url}: \
                \n{response_text}\n{err}"
            );
            Ok(MomentoHttpResponse::Unparseable(response_text))
        }
    }
}

impl From<reqwest::Error> for CliError {
    fn from(e: reqwest::Error) -> Self {
        CliError::new(format!("{e} (reqwest error)")).with_details(format!("{e:#?}"))
    }
}

pub fn unexpectedly_empty_success_from_api() -> CliError {
    CliError::new(
        "Something went wrong! The API claims to have succeeded but gave an empty response. \
         Try using `--verbose` or contacting support@momentohq.com.",
    )
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn test_encode_path_segment_encodes_reserved_characters() {
        assert_eq!(
            encode_path_segment("a/../b c?d#e%").expect("should encode"),
            "a%2F..%2Fb%20c%3Fd%23e%25"
        );
    }

    #[test]
    fn test_encode_path_segment_encodes_non_ascii() {
        assert_eq!(
            encode_path_segment("café").expect("should encode"),
            "caf%C3%A9"
        );
    }

    #[test]
    fn test_encode_path_segment_rejects_dot_segments() {
        for segment in [".", ".."] {
            let err = encode_path_segment(segment).expect_err("should reject dot segment");
            assert_eq!(
                err.msg,
                format!("'{segment}' can't be used as a name or key via the Momento CLI")
            );
        }
    }

    #[test]
    fn test_encode_path_segment_allows_other_dots() {
        for (segment, want) in [
            (".env", ".env"),
            ("v1..2", "v1..2"),
            ("...", "..."),
            ("a/../b", "a%2F..%2Fb"),
        ] {
            assert_eq!(encode_path_segment(segment).expect("should encode"), want);
        }
    }
}
