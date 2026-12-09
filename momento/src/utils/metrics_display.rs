//! Shared formatting for metrics configurations:

use crate::utils::metrics::CustomerMetricsConfig;

use std::fmt;

impl fmt::Display for CustomerMetricsConfig {
    fn fmt(&self, f: &mut fmt::Formatter) -> fmt::Result {
        match self {
            CustomerMetricsConfig::Inherit => {
                write!(f, "inherits configuration")?;
            }
            CustomerMetricsConfig::Disabled => {
                write!(f, "disabled")?;
            }
            CustomerMetricsConfig::CloudWatch {
                customer_iam_role,
                region,
            } => {
                write!(
                    f,
                    "- IAM Role: {}",
                    customer_iam_role.as_deref().unwrap_or(
                        // Just for linting. (Customer role should always be Some by this point.)
                        "(unknown)"
                    )
                )?;
                write!(
                    f,
                    "\n- AWS Region: {}",
                    region.as_deref().unwrap_or("cell default")
                )?;
            }
        }
        Ok(())
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    const ARN: &str = "arn:aws:iam::123456789012:role/my_momento_metrics";

    fn snapshot_settings() -> insta::Settings {
        let mut settings = insta::Settings::clone_current();
        settings.set_prepend_module_to_snapshot(false);
        settings
    }

    #[test]
    fn test_display_metrics_config_with_region() {
        let config = CustomerMetricsConfig::CloudWatch {
            customer_iam_role: Some(ARN.to_string()),
            region: Some("us-east-1".to_string()),
        }
        .to_string();
        assert!(config.contains(ARN));
        assert!(config.contains("us-east-1"));
        snapshot_settings().bind(|| insta::assert_snapshot!(config));
    }

    #[test]
    fn test_display_metrics_config_without_region() {
        let config = CustomerMetricsConfig::CloudWatch {
            customer_iam_role: Some(ARN.to_string()),
            region: None,
        }
        .to_string();
        assert!(config.contains(ARN));
        assert!(config.contains("default") || !config.contains("egion"));
        snapshot_settings().bind(|| insta::assert_snapshot!(config));
    }
}
