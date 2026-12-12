use crate::error::CliError;
use crate::utils::http::{
    call_momento_http_api, call_momento_http_api_raw, MomentoHttpData, MomentoHttpResponse,
};
use momento_cli_opts::object_store::{
    S3_PERSISTENCE_CREATE_ARGS_TEXT, S3_PERSISTENCE_UPDATE_ARGS_TEXT,
};

use http::Method;
use serde::{Deserialize, Serialize};

#[derive(Debug, Serialize, Deserialize, PartialEq)]
#[serde(rename_all = "snake_case")]
pub enum ObjectStorePersistence {
    None,
    S3 {
        bucket: String,
        region: String,
        #[serde(default)]
        prefix: String,
        #[serde(default, skip_serializing_if = "Option::is_none")]
        role_arn: Option<String>,
    },
}

#[derive(Debug, Serialize)]
pub struct ObjectStore {
    pub pool_name: String,
    pub persistence: ObjectStorePersistence,
    pub cache_ttl_millis: u64,
}

#[derive(Debug, Serialize)]
pub struct ObjectStoreUpdate {
    #[serde(skip_serializing_if = "Option::is_none")]
    pub persistence: Option<ObjectStorePersistence>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub cache_ttl_millis: Option<u64>,
}

#[derive(Debug, Serialize, Deserialize)]
pub struct ObjectStoreResponse {
    pub name: String,
    pub object_store_id: String,
    pub pool_name: String,
    pub pool_id: String,
    pub persistence: ObjectStorePersistence,
    pub cache_ttl_millis: u64,
}

#[derive(Debug, Serialize, Deserialize)]
pub struct ListObjectStoresResponse {
    pub object_stores: Vec<ObjectStoreResponse>,
}

/// A create-argument error, followed by what each persistence type needs.
fn create_args_error(reason: &str) -> CliError {
    CliError::new(format!(
        "{reason}\n\n\
         For S3 persistence, specify all of:\n{S3_PERSISTENCE_CREATE_ARGS_TEXT}\n\n\
         For no persistence, use this flag:\n--disable-persistence",
    ))
}

pub fn determine_persistence_create(
    s3_bucket: Option<String>,
    s3_region: Option<String>,
    s3_prefix: Option<String>,
    s3_role_arn: Option<String>,
    disable_persistence: bool,
) -> Result<ObjectStorePersistence, CliError> {
    let has_s3_field =
        s3_bucket.is_some() || s3_region.is_some() || s3_prefix.is_some() || s3_role_arn.is_some();
    match (has_s3_field, disable_persistence) {
        (false, false) => Err(create_args_error("Missing persistence configuration.")),
        (true, false) => {
            if let (Some(bucket), Some(region)) = (s3_bucket, s3_region) {
                Ok(ObjectStorePersistence::S3 {
                    bucket,
                    region,
                    prefix: s3_prefix.unwrap_or_default(),
                    role_arn: s3_role_arn,
                })
            } else {
                Err(create_args_error("Missing argument(s)."))
            }
        }
        (false, true) => Ok(ObjectStorePersistence::None),
        (true, true) => Err(create_args_error("Conflicting argument(s).")),
    }
}

#[allow(clippy::too_many_arguments)]
pub fn determine_persistence_update(
    s3_bucket: Option<String>,
    s3_region: Option<String>,
    s3_prefix: Option<String>,
    remove_s3_prefix: bool,
    s3_role_arn: Option<String>,
    remove_s3_role_arn: bool,
    disable_persistence: bool,
    defaults: ObjectStorePersistence,
) -> Result<Option<ObjectStorePersistence>, CliError> {
    let has_s3_field = s3_bucket.is_some()
        || s3_region.is_some()
        || s3_prefix.is_some()
        || remove_s3_prefix
        || s3_role_arn.is_some()
        || remove_s3_role_arn;
    match (has_s3_field, disable_persistence) {
        (false, false) => Ok(None), // no change
        (true, false) => match defaults {
            ObjectStorePersistence::S3 {
                bucket: default_bucket,
                region: default_region,
                prefix: default_prefix,
                role_arn: default_role_arn,
            } => Ok(Some(ObjectStorePersistence::S3 {
                bucket: s3_bucket.unwrap_or(default_bucket),
                region: s3_region.unwrap_or(default_region),
                prefix: if remove_s3_prefix {
                    String::new()
                } else {
                    s3_prefix.unwrap_or(default_prefix)
                },
                role_arn: if remove_s3_role_arn {
                    None
                } else {
                    s3_role_arn.or(default_role_arn)
                },
            })),
            ObjectStorePersistence::None => {
                if let (Some(bucket), Some(region)) = (s3_bucket, s3_region) {
                    Ok(Some(ObjectStorePersistence::S3 {
                        bucket,
                        region,
                        prefix: s3_prefix.unwrap_or_default(),
                        role_arn: s3_role_arn,
                    }))
                } else {
                    Err(CliError::new(format!(
                        "Missing argument(s).\n\n\
                         To enable S3 persistence, specify all of:\n{S3_PERSISTENCE_CREATE_ARGS_TEXT}\n\n\
                         To disable persistence, use this flag:\n--disable-persistence",
                    )))
                }
            }
        },
        (false, true) => Ok(Some(ObjectStorePersistence::None)),
        (true, true) => Err(CliError::new(format!(
            "Conflicting arguments.\n\n\
             To update S3 persistence, specify one or more of:\n{S3_PERSISTENCE_UPDATE_ARGS_TEXT}\n\n\
             To disable persistence, use this flag:\n--disable-persistence",
        ))),
    }
}

fn build_request_url(endpoint: String, store_name: Option<String>) -> String {
    match store_name {
        None => format!("{endpoint}/v2/objectstore"),
        Some(name) => format!("{endpoint}/v2/objectstore/{name}"),
    }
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

pub fn build_object_url(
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

pub async fn call_store_api(
    method: Method,
    endpoint: String,
    auth_token: String,
    store_name: String,
    data: Option<serde_json::Value>,
) -> Result<MomentoHttpResponse<ObjectStoreResponse>, CliError> {
    call_momento_http_api(
        method,
        build_request_url(endpoint, Some(store_name)),
        auth_token,
        None,
        data.map(MomentoHttpData::Json),
    )
    .await
}

pub async fn call_store_delete_api(
    endpoint: String,
    auth_token: String,
    store_name: String,
) -> Result<String, CliError> {
    call_momento_http_api_raw(
        Method::DELETE,
        build_request_url(endpoint, Some(store_name)),
        auth_token,
        None,
        None,
    )
    .await
}

pub async fn call_store_list_api(
    endpoint: String,
    auth_token: String,
) -> Result<MomentoHttpResponse<ListObjectStoresResponse>, CliError> {
    call_momento_http_api(
        Method::GET,
        build_request_url(endpoint, None),
        auth_token,
        None,
        None,
    )
    .await
}

#[cfg(test)]
mod tests {
    use super::*;

    use serde_json::json;

    // Object URLs //

    #[test]
    fn test_build_object_url() {
        assert_eq!(
            build_object_url("https://api.example.com", "my-store", "my-key", None),
            "https://api.example.com/v2/objectstore/my-store/my-key"
        );
    }

    #[test]
    fn test_build_object_url_with_ttl() {
        assert_eq!(
            build_object_url("https://api.example.com", "my-store", "my-key", Some(60)),
            "https://api.example.com/v2/objectstore/my-store/my-key?ttl_seconds=60"
        );
    }

    #[test]
    fn test_build_object_url_encodes_key() {
        assert_eq!(
            build_object_url("https://api.example.com", "my-store", "a/../b c?d#e%", None),
            "https://api.example.com/v2/objectstore/my-store/a%2F..%2Fb%20c%3Fd%23e%25"
        );
    }

    #[test]
    fn test_build_object_url_encodes_non_ascii_key() {
        assert_eq!(
            build_object_url("https://api.example.com", "my-store", "café", None),
            "https://api.example.com/v2/objectstore/my-store/caf%C3%A9"
        );
    }

    const ARN: &str = "arn:aws:iam::123456789012:role/my_object_store_persistence";

    // Serialization //

    #[test]
    fn test_serialize_store_with_all_fields_for_s3_persistence() {
        let object_store = ObjectStore {
            pool_name: "my-pool".to_string(),
            cache_ttl_millis: 123,
            persistence: ObjectStorePersistence::S3 {
                bucket: "my-bucket".to_string(),
                region: "us-east-1".to_string(),
                prefix: "order".to_string(),
                role_arn: Some(ARN.to_string()),
            },
        };

        assert_eq!(
            json!({
                "pool_name": "my-pool",
                "cache_ttl_millis": 123,
                "persistence": {
                    "s3": {
                        "bucket": "my-bucket",
                        "region": "us-east-1",
                        "prefix": "order",
                        "role_arn": ARN
                    }
                }
            }),
            serde_json::to_value(object_store).expect("object store should serialize")
        )
    }

    // Deserialization //

    #[test]
    fn test_deserialize_store_with_all_fields_for_s3_persistence() {
        let object_store: ObjectStoreResponse = serde_json::from_str(
            r#"{
                "name": "my-store",
                "object_store_id": "os-5e6f7a8b",
                "pool_name": "my-pool",
                "pool_id": "osp-1a2b3c4d",
                "cache_ttl_millis": 123,
                "persistence": {
                    "s3": {
                        "bucket": "my-bucket",
                        "region": "us-east-1",
                        "prefix": "order",
                        "role_arn": "arn:aws:iam::123456789012:role/my_object_store_persistence"
                    }
                }
            }"#,
        )
        .expect("store should deserialize");

        assert_eq!("os-5e6f7a8b", object_store.object_store_id);
        assert_eq!("osp-1a2b3c4d", object_store.pool_id);
        assert_eq!(123, object_store.cache_ttl_millis);

        let ObjectStorePersistence::S3 {
            bucket,
            region,
            prefix,
            role_arn,
        } = object_store.persistence
        else {
            panic!(
                "expected S3 persistence, got {:?}",
                object_store.persistence
            );
        };
        assert_eq!("my-bucket", bucket);
        assert_eq!("us-east-1", region);
        assert_eq!("order", prefix);
        assert_eq!(ARN, role_arn.expect("should have role ARN"));
    }

    #[test]
    fn test_deserialize_store_with_fewest_fields_for_s3_persistence() {
        let object_store: ObjectStoreResponse = serde_json::from_str(
            r#"{
                "name": "my-store",
                "object_store_id": "os-5e6f7a8b",
                "pool_name": "my-pool",
                "pool_id": "osp-1a2b3c4d",
                "cache_ttl_millis": 123,
                "persistence": {
                    "s3": {
                        "bucket": "my-bucket",
                        "region": "us-east-1",
                        "prefix": "order"
                    }
                }
            }"#,
        )
        .expect("store should deserialize");

        assert_eq!("os-5e6f7a8b", object_store.object_store_id);
        assert_eq!("osp-1a2b3c4d", object_store.pool_id);
        assert_eq!(123, object_store.cache_ttl_millis);

        let ObjectStorePersistence::S3 {
            bucket,
            region,
            prefix,
            role_arn,
        } = object_store.persistence
        else {
            panic!(
                "expected S3 persistence, got {:?}",
                object_store.persistence
            );
        };
        assert_eq!("my-bucket", bucket);
        assert_eq!("us-east-1", region);
        assert_eq!("order", prefix);
        assert!(role_arn.is_none());
    }

    #[test]
    fn test_deserialize_store_with_no_persistence() {
        let object_store: ObjectStoreResponse = serde_json::from_str(
            r#"{
                "name": "my-store",
                "object_store_id": "os-5e6f7a8b",
                "pool_name": "my-pool",
                "pool_id": "osp-1a2b3c4d",
                "cache_ttl_millis": 123,
                "persistence": "none"
            }"#,
        )
        .expect("store should deserialize");

        assert_eq!("os-5e6f7a8b", object_store.object_store_id);
        assert_eq!("osp-1a2b3c4d", object_store.pool_id);
        assert_eq!(123, object_store.cache_ttl_millis);
        assert_eq!(ObjectStorePersistence::None, object_store.persistence);
    }

    // Merging updates //

    #[test]
    fn test_determine_persistence_update_falls_back_to_defaults() {
        let update = determine_persistence_update(
            None,
            Some("us-new-1".to_string()),
            Some("new".to_string()),
            false,
            None,
            false,
            false,
            ObjectStorePersistence::S3 {
                bucket: "my-bucket-old".to_string(),
                region: "us-old-1".to_string(),
                prefix: "old".to_string(),
                role_arn: Some(ARN.to_string()),
            },
        )
        .expect("update should succeed");

        let Some(ObjectStorePersistence::S3 {
            bucket,
            region,
            prefix,
            role_arn,
        }) = update
        else {
            panic!("expected S3 persistence, got {:?}", update);
        };
        assert_eq!("my-bucket-old", bucket);
        assert_eq!("us-new-1", region);
        assert_eq!("new", prefix);
        assert_eq!(
            ARN,
            role_arn.expect("should have role ARN"),
            "should keep existing role ARN"
        );
    }

    #[test]
    fn test_determine_persistence_update_replaces_role_arn() {
        let new_arn = "arn:aws:iam::123456789012:role/new";
        let update = determine_persistence_update(
            None,
            None,
            None,
            false,
            Some(new_arn.to_string()),
            false,
            false,
            ObjectStorePersistence::S3 {
                bucket: "my-bucket-old".to_string(),
                region: "us-old-1".to_string(),
                prefix: "old".to_string(),
                role_arn: Some(ARN.to_string()),
            },
        )
        .expect("update should succeed");

        let Some(ObjectStorePersistence::S3 {
            bucket,
            region,
            prefix,
            role_arn,
        }) = update
        else {
            panic!("expected S3 persistence, got {:?}", update);
        };
        assert_eq!("my-bucket-old", bucket);
        assert_eq!("us-old-1", region);
        assert_eq!("old", prefix);
        assert_eq!(
            new_arn,
            role_arn.expect("should have role ARN"),
            "should use new role ARN"
        );
    }

    #[test]
    fn test_determine_persistence_update_removes_prefix() {
        let update = determine_persistence_update(
            None,
            None,
            None,
            true,
            None,
            false,
            false,
            ObjectStorePersistence::S3 {
                bucket: "my-bucket-old".to_string(),
                region: "us-old-1".to_string(),
                prefix: "old-".to_string(),
                role_arn: Some(ARN.to_string()),
            },
        )
        .expect("update should succeed");

        let Some(ObjectStorePersistence::S3 {
            bucket,
            region,
            prefix,
            role_arn,
        }) = update
        else {
            panic!("expected S3 persistence, got {:?}", update);
        };
        assert_eq!("my-bucket-old", bucket);
        assert_eq!("us-old-1", region);
        assert_eq!("", prefix);
        assert_eq!(
            ARN,
            role_arn.expect("should have role ARN"),
            "should use new role ARN"
        );
    }

    #[test]
    fn test_determine_persistence_update_removes_role_arn() {
        let update = determine_persistence_update(
            None,
            None,
            None,
            false,
            None,
            true,
            false,
            ObjectStorePersistence::S3 {
                bucket: "my-bucket-old".to_string(),
                region: "us-old-1".to_string(),
                prefix: "old".to_string(),
                role_arn: Some(ARN.to_string()),
            },
        )
        .expect("update should succeed");

        let Some(ObjectStorePersistence::S3 {
            bucket,
            region,
            prefix,
            role_arn,
        }) = update
        else {
            panic!("expected S3 persistence, got {:?}", update);
        };
        assert_eq!("my-bucket-old", bucket);
        assert_eq!("us-old-1", region);
        assert_eq!("old", prefix);
        assert!(role_arn.is_none());
    }

    #[test]
    fn test_determine_persistence_update_requires_all_fields_to_enable_s3() {
        assert!(determine_persistence_update(
            None,
            Some("us-new-1".to_string()),
            Some("new".to_string()),
            false,
            None,
            false,
            false,
            ObjectStorePersistence::None,
        )
        .is_err());

        assert!(determine_persistence_update(
            None,
            None,
            None,
            false,
            None,
            true,
            false,
            ObjectStorePersistence::None,
        )
        .is_err());
    }

    #[test]
    fn test_determine_persistence_update_enables_s3() {
        let update = determine_persistence_update(
            Some("my-bucket-new".to_string()),
            Some("us-new-1".to_string()),
            None,
            false,
            None,
            false,
            false,
            ObjectStorePersistence::None,
        )
        .expect("update should succeed");

        let Some(ObjectStorePersistence::S3 {
            bucket,
            region,
            prefix,
            role_arn,
        }) = update
        else {
            panic!("expected S3 persistence, got {:?}", update);
        };
        assert_eq!("my-bucket-new", bucket);
        assert_eq!("us-new-1", region);
        assert_eq!("", prefix);
        assert!(role_arn.is_none());
    }
}
