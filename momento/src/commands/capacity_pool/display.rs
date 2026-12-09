use super::utils::{CapacityPoolProvisioning, CapacityPoolResponse, ReservedMemoryPercent};
use crate::utils::pool_display::format_flex_provisioning;

use std::fmt;

/// Empty when the API predates the field, so older cells render as before.
fn format_reserved_memory_line(reserved_memory_percent: Option<ReservedMemoryPercent>) -> String {
    match reserved_memory_percent {
        None => String::new(),
        Some(ReservedMemoryPercent::Percent(percent)) => {
            format!("- Reserved Memory: {percent}%\n")
        }
        Some(ReservedMemoryPercent::Default) => "- Reserved Memory: instance default\n".to_string(),
    }
}

impl fmt::Display for CapacityPoolResponse {
    fn fmt(&self, f: &mut fmt::Formatter) -> fmt::Result {
        write!(f, "Name: {}", self.name)?;
        if !self.pool_id.is_empty() {
            write!(f, "\nID: {}", self.pool_id)?;
        }
        write!(f, "\nStatus: {}", self.status)?;
        write!(
            f,
            "\n{}",
            match &self.provisioning {
                CapacityPoolProvisioning::Cluster {
                    instance_type,
                    shard_count,
                    replicas_per_shard,
                    zones,
                    reserved_memory_percent,
                } => format!(
                    "Cluster Provisioning:\n\
                     - EC2 Instance Type: {instance_type}\n\
                     - Shard Count: {shard_count}\n\
                     - Replicas: {replicas_per_shard} per shard\n\
                     {}\
                     - Availability Zones: {}",
                    format_reserved_memory_line(*reserved_memory_percent),
                    zones.join(", "),
                ),
                CapacityPoolProvisioning::Flex(provisioning) => format!(
                    "Flex Provisioning:\n{}",
                    format_flex_provisioning(provisioning, &self.allocation)
                ),
            }
        )?;
        write!(
            f,
            "\n{}",
            match self.metrics_config.to_string() {
                text if text.contains("\n") => format!("Metrics Config:\n{}", text),
                text => format!("Metrics Config: {}", text),
            }
        )?;
        if let Some(diagnostics) = &self.diagnostics {
            let string = diagnostics.to_string();
            write!(
                f,
                "\nDiagnostics:{}{}",
                if string.contains("\n") { "\n" } else { " " },
                diagnostics
            )?;
        }
        if !self.extra_fields.is_empty() {
            write!(f, "\nAdditional details:")?;
            for (field, value) in &self.extra_fields {
                write!(
                    f,
                    "\n- {field}: {}",
                    serde_json::to_string_pretty(value).unwrap_or_else(|_| format!("{:#?}", value)),
                )?;
            }
        }
        Ok(())
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::utils::{
        metrics::CustomerMetricsConfig,
        pool::{
            CapacityBounds, FlexAllocation, FlexProvisioning, PoolDiagnosticEntry, PoolDiagnostics,
            ReplicationBounds,
        },
        test::field_map,
    };

    use serde_json::json;

    fn snapshot_settings() -> insta::Settings {
        let mut settings = insta::Settings::clone_current();
        settings.set_prepend_module_to_snapshot(false);
        settings
    }

    #[test]
    fn test_display_capacity_pool_with_all_fields_in_flex_mode() {
        let provisioning = CapacityPoolProvisioning::Flex(FlexProvisioning {
            capacity: CapacityBounds {
                min_gib: 32,
                max_gib: 128,
            },
            replication: ReplicationBounds {
                min_replicas_per_shard: 1,
                max_replicas_per_shard: 2,
            },
            family: Some("foo_bar".to_string()),
            zones: vec!["use1-az1".to_string(), "use1-az2".to_string()],
        });
        let diagnostics = PoolDiagnostics(vec![
            PoolDiagnosticEntry::Parsed {
                kind: "scale_blocked_by_utilization".to_string(),
                fields: field_map([
                    ("requested_shard_count", json!(6)),
                    ("state", json!("resolved")),
                    (
                        "message",
                        json!("The requested configuration is smaller than the pool's current data; retrying until it fits."),
                    ),
                    ("requested_instance_type", json!("r7g.xlarge")),
                    ("data_approx", json!("42 GiB")),
                    ("capacity_approx", json!("32 GiB")),
                    ("first_observed_epoch_seconds", json!(1719360000)),
                    ("last_observed_epoch_seconds", json!(1719363600)),
                ]),
            },
            PoolDiagnosticEntry::Parsed {
                kind: "something_something".to_string(),
                fields: field_map([]),
            },
            PoolDiagnosticEntry::Parsed {
                kind: "something_else".to_string(),
                fields: field_map([]),
            },
        ]);
        let response = CapacityPoolResponse {
            name: "hello world".to_string(),
            pool_id: "cp-1a2b3c4d".to_string(),
            provisioning,
            status: "creating".to_string(),
            metrics_config: CustomerMetricsConfig::Inherit,
            diagnostics: Some(diagnostics),
            allocation: FlexAllocation {
                current_capacity_gib: Some(40),
                current_replicas_per_shard: Some(2),
                target_capacity_gib: Some(128),
                target_replicas_per_shard: Some(1),
            },
            extra_fields: field_map([
                ("abc", json!({"X": "x", "Y": "y", "Z": "z"})),
                ("hello", json!("world")),
                ("answer", json!(42)),
            ]),
        };

        snapshot_settings().bind(|| insta::assert_snapshot!(response.to_string()));
    }

    #[test]
    fn test_display_capacity_pool_with_no_current_values_in_flex_mode() {
        let provisioning = CapacityPoolProvisioning::Flex(FlexProvisioning {
            capacity: CapacityBounds {
                min_gib: 32,
                max_gib: 128,
            },
            replication: ReplicationBounds {
                min_replicas_per_shard: 1,
                max_replicas_per_shard: 2,
            },
            family: Some("foo_bar".to_string()),
            zones: vec!["use1-az1".to_string(), "use1-az2".to_string()],
        });
        let diagnostics = PoolDiagnostics(vec![
            PoolDiagnosticEntry::Parsed {
                kind: "something_something".to_string(),
                fields: field_map([
                    ("state", json!("active")),
                    ("message", json!("Something's wrong")),
                ]),
            },
            PoolDiagnosticEntry::Parsed {
                kind: "something_else".to_string(),
                fields: field_map([]),
            },
        ]);
        let response = CapacityPoolResponse {
            name: "hello world".to_string(),
            pool_id: "cp-1a2b3c4d".to_string(),
            provisioning,
            status: "creating".to_string(),
            metrics_config: CustomerMetricsConfig::CloudWatch {
                customer_iam_role: Some("arn:aws:iam::123456789012:my_momento_metrics".to_string()),
                region: None,
            },
            diagnostics: Some(diagnostics),
            // create-pool sends back only the requested ranges, no current/concrete values
            allocation: FlexAllocation {
                current_capacity_gib: None,
                current_replicas_per_shard: None,
                target_capacity_gib: None,
                target_replicas_per_shard: None,
            },
            extra_fields: field_map([("answer", json!(42))]),
        };

        snapshot_settings().bind(|| insta::assert_snapshot!(response.to_string()));
    }

    #[test]
    fn test_display_capacity_pool_with_all_fields_in_cluster_mode() {
        let provisioning = CapacityPoolProvisioning::Cluster {
            reserved_memory_percent: Some(ReservedMemoryPercent::Percent(30)),
            instance_type: "r7g.xlarge".to_string(),
            shard_count: 3,
            replicas_per_shard: 1,
            zones: vec![
                "use1-az3".to_string(),
                "use1-az4".to_string(),
                "use1-az5".to_string(),
            ],
        };
        let diagnostics = PoolDiagnostics(vec![
            PoolDiagnosticEntry::Parsed {
                kind: "scale_blocked_by_utilization".to_string(),
                fields: field_map([
                    ("requested_shard_count", json!(6)),
                    ("state", json!("resolved")),
                    (
                        "message",
                        json!("The requested configuration is smaller than the pool's current data; retrying until it fits."),
                    ),
                    ("requested_instance_type", json!("r7g.xlarge")),
                    ("data_approx", json!("42 GiB")),
                    ("capacity_approx", json!("32 GiB")),
                    ("first_observed_epoch_seconds", json!(1719360000)),
                    ("last_observed_epoch_seconds", json!(1719363600)),
                ]),
            },
            PoolDiagnosticEntry::Parsed {
                kind: "something_something".to_string(),
                fields: field_map([]),
            },
            PoolDiagnosticEntry::Parsed {
                kind: "something_else".to_string(),
                fields: field_map([]),
            },
        ]);
        let response = CapacityPoolResponse {
            name: "hello world".to_string(),
            pool_id: "cp-1a2b3c4d".to_string(),
            provisioning,
            status: "creating".to_string(),
            metrics_config: CustomerMetricsConfig::CloudWatch {
                customer_iam_role: Some("arn:aws:iam::123456789012:my_momento_metrics".to_string()),
                region: None,
            },
            diagnostics: Some(diagnostics),
            allocation: FlexAllocation {
                current_capacity_gib: None,
                current_replicas_per_shard: None,
                target_capacity_gib: None,
                target_replicas_per_shard: None,
            },
            extra_fields: field_map([
                ("abc", json!({"X": "x", "Y": "y", "Z": "z"})),
                ("hello", json!("world")),
                ("answer", json!(42)),
            ]),
        };

        snapshot_settings().bind(|| insta::assert_snapshot!(response.to_string()));
    }

    #[test]
    fn test_display_capacity_pool_with_empty_diagnostics() {
        let provisioning = CapacityPoolProvisioning::Cluster {
            reserved_memory_percent: None,
            instance_type: "r7g.xlarge".to_string(),
            shard_count: 3,
            replicas_per_shard: 1,
            zones: vec!["usw2-az1".to_string()],
        };
        let response = CapacityPoolResponse {
            name: "hello world".to_string(),
            pool_id: "cp-1a2b3c4d".to_string(),
            provisioning,
            status: "creating".to_string(),
            metrics_config: CustomerMetricsConfig::Disabled,
            diagnostics: Some(PoolDiagnostics(vec![])),
            allocation: FlexAllocation {
                current_capacity_gib: None,
                current_replicas_per_shard: None,
                target_capacity_gib: None,
                target_replicas_per_shard: None,
            },
            extra_fields: field_map([
                ("abc", json!({"X": "x", "Y": "y", "Z": "z"})),
                ("hello", json!("world")),
                ("answer", json!(42)),
            ]),
        };

        snapshot_settings().bind(|| insta::assert_snapshot!(response.to_string()));
    }

    #[test]
    fn test_display_capacity_pool_with_no_diagnostics() {
        let provisioning = CapacityPoolProvisioning::Cluster {
            reserved_memory_percent: None,
            instance_type: "r7g.xlarge".to_string(),
            shard_count: 3,
            replicas_per_shard: 1,
            zones: vec!["usw2-az1".to_string()],
        };
        let response = CapacityPoolResponse {
            name: "hello world".to_string(),
            pool_id: "cp-1a2b3c4d".to_string(),
            provisioning,
            status: "creating".to_string(),
            metrics_config: CustomerMetricsConfig::Disabled,
            diagnostics: None,
            allocation: FlexAllocation {
                current_capacity_gib: None,
                current_replicas_per_shard: None,
                target_capacity_gib: None,
                target_replicas_per_shard: None,
            },
            extra_fields: field_map([
                ("abc", json!({"X": "x", "Y": "y", "Z": "z"})),
                ("hello", json!("world")),
                ("answer", json!(42)),
            ]),
        };

        snapshot_settings().bind(|| insta::assert_snapshot!(response.to_string()));
    }

    #[test]
    fn test_display_capacity_pool_with_no_additional_fields() {
        let provisioning = CapacityPoolProvisioning::Cluster {
            reserved_memory_percent: Some(ReservedMemoryPercent::Default),
            instance_type: "r7g.xlarge".to_string(),
            shard_count: 3,
            replicas_per_shard: 1,
            zones: vec!["usw2-az1".to_string()],
        };
        let diagnostics = PoolDiagnostics(vec![
            PoolDiagnosticEntry::Parsed {
                kind: "something_something".to_string(),
                fields: field_map([
                    ("state", json!("active")),
                    ("message", json!("Something's wrong")),
                ]),
            },
            PoolDiagnosticEntry::Parsed {
                kind: "something_else".to_string(),
                fields: field_map([]),
            },
        ]);
        let response = CapacityPoolResponse {
            name: "hello world".to_string(),
            pool_id: "cp-1a2b3c4d".to_string(),
            provisioning,
            status: "creating".to_string(),
            metrics_config: CustomerMetricsConfig::Disabled,
            diagnostics: Some(diagnostics),
            allocation: FlexAllocation {
                current_capacity_gib: None,
                current_replicas_per_shard: None,
                target_capacity_gib: None,
                target_replicas_per_shard: None,
            },
            extra_fields: serde_json::Map::new(),
        };

        snapshot_settings().bind(|| insta::assert_snapshot!(response.to_string()));
    }

    #[test]
    fn test_deserialize_through_display() {
        let response: CapacityPoolResponse = serde_json::from_str(
            r#"{
                "name": "hello world",
                "pool_id": "cp-1a2b3c4d",
                "status": "creating",
                "provisioning": {
                    "managed": {
                        "capacity": {"min_gib": 32, "max_gib": 128},
                        "replication": {
                            "min_replicas_per_shard": 1,
                            "max_replicas_per_shard": 2
                        },
                        "family": "foo_bar",
                        "zones": ["use1-az1", "use1-az2"]
                    }
                },
                "metrics_config": "disabled",
                "diagnostics": [
                    {
                        "insufficient_capacity": {
                            "state": "resolved",
                            "message": "Insufficient r7g.xlarge capacity in use1-az1.",
                            "instance_type": "r7g.xlarge",
                            "availability_zones": ["use1-az1"],
                            "first_observed_epoch_seconds": 1719360000,
                            "last_observed_epoch_seconds": 1719363600
                        }
                    },
                    { "something_something": {} },
                    { "something_else": {} }
                ],
                "current_capacity_gib": 40,
                "current_replicas_per_shard": 2,
                "abc": {"X": "x", "Y": "y", "Z": "z"},
                "hello": "world",
                "answer": 42
            }"#,
        )
        .expect("should parse a capacity pool");

        snapshot_settings().bind(|| insta::assert_snapshot!(response.to_string()));
    }
}
