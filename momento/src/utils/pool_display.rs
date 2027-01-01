//! Shared formatting for capacity pools and object store pools:

use crate::utils::pool::{
    FlexAllocation, FlexProvisioning, PoolDiagnosticEntry, PoolDiagnostics, PoolFamilyResponse,
};

use chrono::prelude::DateTime;
use std::fmt;

// Pool provisioning:

fn annotate_allocation(range: String, current: Option<u32>, target: Option<u32>) -> String {
    match (current, target) {
        (None, None) => range,
        (None, Some(target)) => format!("{range} (target {target})"),
        (Some(current), None) => format!("{range} (currently {current})"),
        (Some(current), Some(target)) => format!("{range} (currently {current}, target {target})"),
    }
}

pub fn format_flex_provisioning(
    provisioning: &FlexProvisioning,
    allocation: &FlexAllocation,
) -> String {
    let capacity = annotate_allocation(
        format!(
            "{}..{} GiB",
            provisioning.capacity.min_gib, provisioning.capacity.max_gib
        ),
        allocation.current_capacity_gib,
        allocation.target_capacity_gib,
    );
    let replication = annotate_allocation(
        format!(
            "{}..{} per shard",
            provisioning.replication.min_replicas_per_shard,
            provisioning.replication.max_replicas_per_shard,
        ),
        allocation.current_replicas_per_shard,
        allocation.target_replicas_per_shard,
    );
    let family_name = provisioning.family.as_deref().unwrap_or(
        // Note: This should never happen; server always returns a family name.
        "(unknown)",
    );
    format!(
        "- Capacity: {capacity}\n\
         - Replicas: {replication}\n\
         - Family: {family_name}\n\
         - Availability Zones: {}",
        provisioning.zones.join(", ")
    )
}

// Pool families:

impl fmt::Display for PoolFamilyResponse {
    fn fmt(&self, f: &mut fmt::Formatter) -> fmt::Result {
        if self.is_default {
            write!(f, "* Family: {}", self.name)?;
            write!(
                f,
                "\n  (This is the cell's/endpoint's current default family.)"
            )?;
        } else {
            write!(f, "Family: {}", self.name)?;
        }
        write!(f, "\nMin Capacity: {} GiB", self.min_capacity_gib)?;
        write!(f, "\nMax Capacity: {} GiB", self.max_capacity_gib)?;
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

// Pool diagnostics:

/// Fields worth reading first; everything else follows in the order the API sent it.
const LEADING_DIAGNOSTIC_FIELDS: [&str; 2] = ["state", "message"];

/// Fields (like `first_observed_epoch_seconds`) to pretty print as a date.
const EPOCH_SECONDS_SUFFIX: &str = "_epoch_seconds";

fn format_diagnostic_field_name(name: &str) -> String {
    name.strip_suffix(EPOCH_SECONDS_SUFFIX)
        .unwrap_or(name)
        .replace('_', " ")
}

fn format_diagnostic_field_value(name: &str, value: &serde_json::Value) -> String {
    match value {
        serde_json::Value::String(text) => text.clone(),
        serde_json::Value::Number(number) => {
            if name.ends_with(EPOCH_SECONDS_SUFFIX) {
                match number
                    .as_i64()
                    .and_then(|seconds| DateTime::from_timestamp(seconds, 0))
                {
                    Some(datetime) => datetime.to_string(),
                    None => format!("{number} (epoch seconds)"),
                }
            } else {
                number.to_string()
            }
        }
        serde_json::Value::Array(items) => items
            .iter()
            .map(|value| format_diagnostic_field_value(name, value))
            .collect::<Vec<_>>()
            .join(", "),
        other => other.to_string(),
    }
}

impl fmt::Display for PoolDiagnosticEntry {
    fn fmt(&self, f: &mut fmt::Formatter) -> fmt::Result {
        let (kind, fields) = match self {
            Self::Parsed { kind, fields } => (kind, fields),
            Self::Unparseable(raw) => {
                return write!(
                    f,
                    "- Unrecognized diagnostic: {}",
                    serde_json::to_string_pretty(raw).unwrap_or_else(|_| format!("{:#?}", raw))
                )
            }
        };
        write!(f, "- {kind}")?;
        for name in LEADING_DIAGNOSTIC_FIELDS {
            if let Some(value) = fields.get(name) {
                write!(
                    f,
                    "\n  {}: {}",
                    format_diagnostic_field_name(name),
                    format_diagnostic_field_value(name, value)
                )?;
            }
        }
        for (name, value) in fields {
            if !LEADING_DIAGNOSTIC_FIELDS.contains(&name.as_str()) {
                write!(
                    f,
                    "\n  {}: {}",
                    format_diagnostic_field_name(name),
                    format_diagnostic_field_value(name, value)
                )?;
            }
        }
        Ok(())
    }
}

impl fmt::Display for PoolDiagnostics {
    fn fmt(&self, f: &mut fmt::Formatter) -> fmt::Result {
        if self.0.is_empty() {
            return write!(f, "(none)");
        }
        write!(
            f,
            "{}",
            self.0
                .iter()
                .map(|diagnostic| diagnostic.to_string())
                .collect::<Vec<String>>()
                .join("\n")
        )?;
        Ok(())
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::utils::{
        pool::{CapacityBounds, ReplicationBounds},
        test::field_map,
    };

    use serde_json::json;

    fn snapshot_settings() -> insta::Settings {
        let mut settings = insta::Settings::clone_current();
        settings.set_prepend_module_to_snapshot(false);
        settings
    }

    #[test]
    fn test_format_flex_provisioning_with_current_values() {
        let provisioning = FlexProvisioning {
            capacity: CapacityBounds {
                min_gib: 32,
                max_gib: 128,
            },
            replication: ReplicationBounds {
                min_replicas_per_shard: 1,
                max_replicas_per_shard: 2,
            },
            family: Some("foo_bar".to_string()),
            zones: vec!["use1-az1".to_string()],
        };
        let allocation = FlexAllocation {
            current_capacity_gib: Some(40),
            current_replicas_per_shard: Some(2),
            target_capacity_gib: None,
            target_replicas_per_shard: None,
        };

        snapshot_settings()
            .bind(|| insta::assert_snapshot!(format_flex_provisioning(&provisioning, &allocation)));
    }

    #[test]
    fn test_format_flex_provisioning_with_target_values() {
        let provisioning = FlexProvisioning {
            capacity: CapacityBounds {
                min_gib: 32,
                max_gib: 128,
            },
            replication: ReplicationBounds {
                min_replicas_per_shard: 1,
                max_replicas_per_shard: 2,
            },
            family: Some("foo_bar".to_string()),
            zones: vec!["use1-az1".to_string()],
        };
        let allocation = FlexAllocation {
            current_capacity_gib: None,
            current_replicas_per_shard: None,
            target_capacity_gib: Some(128),
            target_replicas_per_shard: Some(1),
        };

        snapshot_settings()
            .bind(|| insta::assert_snapshot!(format_flex_provisioning(&provisioning, &allocation)));
    }

    #[test]
    fn test_format_flex_provisioning_with_current_and_target_values() {
        let provisioning = FlexProvisioning {
            capacity: CapacityBounds {
                min_gib: 32,
                max_gib: 128,
            },
            replication: ReplicationBounds {
                min_replicas_per_shard: 1,
                max_replicas_per_shard: 2,
            },
            family: Some("foo_bar".to_string()),
            zones: vec!["use1-az1".to_string()],
        };
        let allocation = FlexAllocation {
            current_capacity_gib: Some(40),
            current_replicas_per_shard: Some(2),
            target_capacity_gib: Some(128),
            target_replicas_per_shard: Some(1),
        };

        snapshot_settings()
            .bind(|| insta::assert_snapshot!(format_flex_provisioning(&provisioning, &allocation)));
    }

    #[test]
    fn test_format_flex_provisioning_with_family() {
        let provisioning = FlexProvisioning {
            capacity: CapacityBounds {
                min_gib: 32,
                max_gib: 128,
            },
            replication: ReplicationBounds {
                min_replicas_per_shard: 1,
                max_replicas_per_shard: 2,
            },
            family: Some("foo_bar".to_string()),
            zones: vec!["use1-az1".to_string()],
        };
        let allocation = FlexAllocation {
            current_capacity_gib: None,
            current_replicas_per_shard: None,
            target_capacity_gib: None,
            target_replicas_per_shard: None,
        };

        snapshot_settings()
            .bind(|| insta::assert_snapshot!(format_flex_provisioning(&provisioning, &allocation)));
    }

    #[test]
    fn test_format_diagnostic_field_value_parses_timestamps() {
        assert_eq!(
            "2024-06-26 00:00:00 UTC",
            format_diagnostic_field_value("first_observed_epoch_seconds", &json!(1719360000)),
        );
        assert_eq!(
            "2024-06-26 01:00:00 UTC",
            format_diagnostic_field_value("last_observed_epoch_seconds", &json!(1719363600)),
        );
        assert_eq!(
            "9223372036854775807 (epoch seconds)",
            format_diagnostic_field_value(
                "resolved_epoch_seconds",
                &json!(serde_json::Number::from(i64::MAX))
            ),
        );
    }

    #[test]
    fn test_display_diagnostic_with_state_and_message_first() {
        let diagnostic = PoolDiagnosticEntry::Parsed {
            kind: "something_something".to_string(),
            fields: field_map([
                ("instance_type", json!("r7g.xlarge")),
                ("state", json!("active")),
                ("zone", json!("use1-az1")),
                ("observed", json!("today")),
                ("message", json!("Something's wrong")),
            ]),
        };

        let string = diagnostic.to_string();
        assert!(
            string.starts_with(
                "- something_something\n  \
                   state: active\n  \
                   message: Something's wrong\n"
            ),
            "should display diagnostic's state and message first, got:\n{string}"
        );
    }

    #[test]
    fn test_display_diagnostic_various_field_types_in_api_order() {
        let diagnostic = PoolDiagnosticEntry::Parsed {
            kind: "something_something".to_string(),
            fields: field_map([
                ("instance_type", json!("r7g.xlarge")),
                ("state", json!("active")),
                ("zones", json!(["use1-az1", "use1-az2", "use1-az3"])),
                ("observed", json!(1719360000)),
                ("message", json!("Something's wrong")),
            ]),
        };

        let string = diagnostic.to_string();
        assert!(
            string.ends_with(
                "\n  \
                     instance type: r7g.xlarge\n  \
                     zones: use1-az1, use1-az2, use1-az3\n  \
                     observed: 1719360000"
            ),
            "should display all field types and preserve API order, got:\n{string}"
        );
    }

    #[test]
    fn test_display_diagnostic_placeholder_when_empty_diagnostics() {
        assert_eq!("(none)", PoolDiagnostics(vec![]).to_string());
    }

    #[test]
    fn test_display_diagnostic_as_raw_json_when_unrecognized() {
        snapshot_settings().bind(|| {
            insta::assert_snapshot!(
                PoolDiagnosticEntry::Unparseable(json!({"answer": 42})).to_string()
            )
        });
    }

    #[test]
    fn test_display_diagnostics_with_both_recognized_and_unrecognized() {
        let diagnostics = PoolDiagnostics(vec![
            PoolDiagnosticEntry::Unparseable(json!({"surprise": 42})),
            PoolDiagnosticEntry::Parsed {
                kind: "stuck".to_string(),
                fields: field_map([("state", json!("active"))]),
            },
        ]);

        snapshot_settings().bind(|| insta::assert_snapshot!(diagnostics.to_string()));
    }

    #[test]
    fn test_display_family_with_all_fields() {
        let response = PoolFamilyResponse {
            name: "foo_bar".to_string(),
            is_default: true,
            min_capacity_gib: 5,
            max_capacity_gib: 9876,
            extra_fields: serde_json::Map::new(),
        };
        snapshot_settings().bind(|| insta::assert_snapshot!(response.to_string()));
    }

    #[test]
    fn test_display_family_with_extra_fields() {
        let response = PoolFamilyResponse {
            name: "foo_bar".to_string(),
            is_default: true,
            min_capacity_gib: 5,
            max_capacity_gib: 9876,
            extra_fields: field_map([
                ("abc", json!({"X": "x", "Y": "y", "Z": "z"})),
                ("hello", json!("world")),
                ("answer", json!(42)),
            ]),
        };
        snapshot_settings().bind(|| insta::assert_snapshot!(response.to_string()));
    }

    #[test]
    fn test_display_family_with_fewest_fields() {
        let response = PoolFamilyResponse {
            name: "hello_world".to_string(),
            is_default: false,
            min_capacity_gib: 5,
            max_capacity_gib: 9876,
            extra_fields: serde_json::Map::new(),
        };
        snapshot_settings().bind(|| insta::assert_snapshot!(response.to_string()));
    }
}
