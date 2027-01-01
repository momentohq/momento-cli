//! Shared structs & utils for capacity pools and object store pools:

use crate::error::CliError;
use crate::utils::http::MomentoHttpResponse;
use momento_cli_opts::Bounds;

use serde::{Deserialize, Serialize};

// Pool provisioning:

#[derive(Debug, Serialize, Deserialize, Clone)]
pub struct CapacityBounds {
    pub min_gib: u32,
    pub max_gib: u32,
}

#[derive(Debug, Serialize, Deserialize, Clone)]
pub struct ReplicationBounds {
    pub min_replicas_per_shard: u32,
    pub max_replicas_per_shard: u32,
}

impl From<Bounds> for CapacityBounds {
    fn from(bounds: Bounds) -> Self {
        Self {
            min_gib: bounds.min,
            max_gib: bounds.max,
        }
    }
}

impl From<Bounds> for ReplicationBounds {
    fn from(bounds: Bounds) -> Self {
        Self {
            min_replicas_per_shard: bounds.min,
            max_replicas_per_shard: bounds.max,
        }
    }
}

#[derive(Debug, Serialize, Deserialize)]
pub struct FlexProvisioning {
    pub capacity: CapacityBounds,
    pub replication: ReplicationBounds,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub family: Option<String>,
    pub zones: Vec<String>,
}

#[derive(Debug, Serialize, Deserialize)]
pub struct FlexAllocation {
    /// The capacity the pool demonstrably provided in its last settled state.
    pub current_capacity_gib: Option<u32>,
    /// The replication the pool demonstrably provided in its last settled state.
    pub current_replicas_per_shard: Option<u32>,
    /// The capacity this pool is converging to; equal to current_capacity_gib except while a scale is in flight.
    pub target_capacity_gib: Option<u32>,
    /// The replication the pool is converging to; equal to current_replicas_per_shard except while a scale is in flight.
    pub target_replicas_per_shard: Option<u32>,
}

#[derive(Debug, Clone, Copy, PartialEq)]
pub enum PoolProvisioningMode {
    Cluster,
    Flex,
}

/// The single, pinned `--replicas-per-shard` that's required by cluster-/explicit-mode provisioning.
pub fn pinned(bounds: Bounds) -> Result<u32, CliError> {
    (bounds.min == bounds.max)
        .then_some(bounds.min)
        .ok_or_else(|| {
            CliError::new(
                "cluster-mode pools take a single --replicas-per-shard (e.g. 2); \
                 ranges are for flex-mode pools",
            )
        })
}

// Pool families and instance types:

#[derive(Debug, Serialize, Clone, PartialEq)]
#[serde(rename_all = "snake_case")]
pub enum PoolFamilyUpdate {
    CellDefault,
    Name(String),
}

#[derive(Debug, Serialize, Deserialize)]
pub struct PoolFamilyResponse {
    pub name: String,
    pub is_default: bool,
    pub min_capacity_gib: u32,
    pub max_capacity_gib: u32,
    #[serde(flatten)]
    pub extra_fields: serde_json::Map<String, serde_json::Value>,
}

#[derive(Debug, Serialize, Deserialize)]
pub struct DiscoverFamiliesResponse {
    pub families: Vec<PoolFamilyResponse>,
}

#[derive(Debug, Serialize, Deserialize)]
pub struct DiscoverInstanceTypesResponse {
    pub instance_types: Vec<String>,
}

/// Server's static routes for families, instance types, etc. overlap with the /<name> routes,
/// so return an error if one of those static routes responded.
pub fn reject_discover_response<T>(
    response: &MomentoHttpResponse<T>,
    pool_name: &str,
    pool_type: &str,
    pool_command: &str,
) -> Result<(), CliError> {
    let MomentoHttpResponse::Unparseable(text) = response else {
        return Ok(());
    };
    let subcommand = if serde_json::from_str::<DiscoverFamiliesResponse>(text).is_ok() {
        "families"
    } else if serde_json::from_str::<DiscoverInstanceTypesResponse>(text).is_ok() {
        "instance-types"
    } else {
        return Ok(());
    };
    Err(CliError::new(format!(
        "'{pool_name}' is not a valid {pool_type} name. \
         Do you mean `momento {pool_command} discover {subcommand}`?"
    )))
}

pub fn determine_family_update(
    family_name: Option<String>,
    default_family: bool,
) -> Option<PoolFamilyUpdate> {
    if default_family {
        Some(PoolFamilyUpdate::CellDefault)
    } else {
        family_name.map(PoolFamilyUpdate::Name)
    }
}

// Pool diagnostics:

/// A single diagnostic, which the API sends as a one-entry object keyed by kind:
/// `{"insufficient_capacity": {"state": "active", ...}}`. The fields vary by kind,
/// so we keep them as raw JSON rather than modelling every variant.
#[derive(Debug, Serialize, Deserialize, PartialEq)]
#[serde(from = "serde_json::Value")]
pub enum PoolDiagnosticEntry {
    Parsed {
        kind: String,
        fields: serde_json::Map<String, serde_json::Value>,
    },
    Unparseable(serde_json::Value),
}

impl From<serde_json::Value> for PoolDiagnosticEntry {
    fn from(entry: serde_json::Value) -> Self {
        let (kind, fields) = match entry {
            serde_json::Value::Object(entry) if entry.len() == 1 => {
                entry.into_iter().next().expect("length checked above")
            }
            other => return Self::Unparseable(other),
        };
        match fields {
            serde_json::Value::Object(fields) => Self::Parsed { kind, fields },
            other => Self::Unparseable(serde_json::Value::Object(
                [(kind, other)].into_iter().collect(),
            )),
        }
    }
}

#[derive(Debug, Default, Serialize, Deserialize)]
pub struct PoolDiagnostics(pub Vec<PoolDiagnosticEntry>);

#[cfg(test)]
mod tests {
    use super::*;
    use crate::utils::test::field_map;

    use serde_json::json;

    fn parse_diagnostic(json: &str) -> PoolDiagnosticEntry {
        serde_json::from_str(json).expect("should parse diagnostic")
    }

    #[test]
    fn test_deserialize_diagnostic_by_its_kind() {
        let diagnostic = parse_diagnostic(
            r#"{
                "insufficient_capacity": {
                    "state": "active",
                    "message": "Insufficient r7g.xlarge capacity in use1-az1.",
                    "instance_type": "r7g.xlarge",
                    "availability_zones": ["use1-az1"],
                    "first_observed_epoch_seconds": 1719360000,
                    "last_observed_epoch_seconds": 1719363600
                }
            }"#,
        );

        let PoolDiagnosticEntry::Parsed { kind, fields } = diagnostic else {
            panic!("expected a recognized diagnostic");
        };
        assert_eq!("insufficient_capacity", kind);
        assert!(!fields.is_empty());
    }

    #[test]
    fn test_deserialize_diagnostic_with_various_field_types() {
        let diagnostic = parse_diagnostic(
            r#"{
                "something_something": {
                    "state": "active",
                    "zones": ["use1-az1"],
                    "observed": 1719360000
                }
            }"#,
        );

        let PoolDiagnosticEntry::Parsed { fields, .. } = diagnostic else {
            panic!("expected a recognized diagnostic");
        };
        assert_eq!(Some(&json!("active")), fields.get("state"));
        assert_eq!(Some(&json!(["use1-az1"])), fields.get("zones"));
        assert_eq!(Some(&json!(1719360000)), fields.get("observed"));
    }

    #[test]
    fn test_deserialize_diagnostic_fields_in_api_order() {
        let diagnostic = parse_diagnostic(
            r#"{
                "insufficient_capacity": {
                    "state": "active",
                    "instance_type": "r7g.xlarge",
                    "availability_zones": ["use1-az1"],
                    "first_observed_epoch_seconds": 1719360000,
                    "message": "hello world",
                    "last_observed_epoch_seconds": 1719363600
                }
            }"#,
        );

        let PoolDiagnosticEntry::Parsed { fields, .. } = diagnostic else {
            panic!("expected a recognized diagnostic");
        };
        assert_eq!(
            vec![
                "state",
                "instance_type",
                "availability_zones",
                "first_observed_epoch_seconds",
                "message",
                "last_observed_epoch_seconds",
            ],
            fields.keys().collect::<Vec<&String>>()
        );
    }

    #[test]
    fn test_deserialize_diagnostic_as_raw_json_when_unrecognized() {
        for (json, want) in [
            (r#"{}"#, json!({})),
            (r#"{"a": {}, "b": {}}"#, json!({"a": {}, "b": {}})),
            (r#"{"answer": 42}"#, json!({"answer": 42})),
            (r#""a""#, json!("a")),
        ] {
            let diagnostic = parse_diagnostic(json);
            assert_eq!(
                PoolDiagnosticEntry::Unparseable(want),
                diagnostic,
                "{json} should survive parsing as raw json, got {diagnostic:?}"
            );
        }
    }

    #[test]
    fn test_deserialize_diagnostics_with_both_recognized_and_unrecognized() {
        let diagnostics = serde_json::from_str::<PoolDiagnostics>(
            r#"[{"answer": 42}, {"stuck": {"state": "active"}}]"#,
        )
        .expect("should parse all diagnostics")
        .0;

        assert_eq!(
            vec![
                PoolDiagnosticEntry::Unparseable(json!({"answer": 42})),
                PoolDiagnosticEntry::Parsed {
                    kind: "stuck".to_string(),
                    fields: field_map([("state", json!("active"))]),
                }
            ],
            diagnostics
        );
    }

    fn check_unparseable(text: &str, pool_name: &str) -> Result<(), CliError> {
        let response = MomentoHttpResponse::<()>::Unparseable(text.to_string());
        reject_discover_response(
            &response,
            pool_name,
            "object store pool",
            "object-store-pool",
        )
    }

    #[test]
    fn test_reject_discover_response_for_families() {
        let family = json!({
            "name": "foo",
            "is_default": true,
            "min_capacity_gib": 1,
            "max_capacity_gib": 10,
        });
        for families in [json!([]), json!([family])] {
            let text = json!({ "families": families }).to_string();
            let err = check_unparseable(&text, "families")
                .expect_err("families response should be rejected");
            assert_eq!(
                "'families' is not a valid object store pool name. \
                 Do you mean `momento object-store-pool discover families`?",
                err.msg
            );
        }
    }

    #[test]
    fn test_reject_discover_response_for_instance_types() {
        let err = check_unparseable(r#"{"instance_types": ["r7g.xlarge"]}"#, "instance_types")
            .expect_err("instance types response should be rejected");
        assert_eq!(
            "'instance_types' is not a valid object store pool name. \
             Do you mean `momento object-store-pool discover instance-types`?",
            err.msg
        );
    }

    #[test]
    fn test_reject_discover_response_allows_other_responses() {
        for text in ["", "not json", r#"{"name": "my-pool"}"#] {
            assert!(
                check_unparseable(text, "my-pool").is_ok(),
                "should not reject {text:?}"
            );
        }
        let parsed = MomentoHttpResponse::Parsed(());
        assert!(reject_discover_response(&parsed, "my-pool", "capacity pool", "pool").is_ok());
    }
}
