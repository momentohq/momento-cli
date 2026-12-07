use super::utils::{ObjectStorePersistence, ObjectStoreResponse};

use std::fmt;

impl fmt::Display for ObjectStorePersistence {
    fn fmt(&self, f: &mut fmt::Formatter) -> fmt::Result {
        match self {
            ObjectStorePersistence::None => write!(f, "Persistence: disabled"),
            ObjectStorePersistence::S3 {
                bucket,
                region,
                prefix,
                role_arn,
            } => write!(
                f,
                "S3 Persistence:\n\
                 - Bucket Name: {bucket}\n\
                 - AWS Region: {region}\n\
                 - Key Prefix: {}\n\
                 - IAM Role: {}",
                if prefix.is_empty() { "(none)" } else { prefix },
                role_arn.clone().unwrap_or("(none)".to_string()),
            ),
        }
    }
}

impl fmt::Display for ObjectStoreResponse {
    fn fmt(&self, f: &mut fmt::Formatter) -> fmt::Result {
        write!(f, "Name: {}", self.name)?;
        if !self.object_store_id.is_empty() {
            write!(f, "\nID: {}", self.object_store_id)?;
        }
        write!(f, "\nObject Store Pool: {}", self.pool_name)?;
        if !self.pool_id.is_empty() {
            write!(f, " ({})", self.pool_id)?;
        }
        write!(f, "\nCache TTL: {} milliseconds", self.cache_ttl_millis)?;
        write!(f, "\n{}", self.persistence)?;
        Ok(())
    }
}

#[cfg(test)]
mod tests {
    use super::super::utils::ObjectStorePersistence;
    use super::*;

    fn snapshot_settings() -> insta::Settings {
        let mut settings = insta::Settings::clone_current();
        settings.set_prepend_module_to_snapshot(false);
        settings
    }

    const ARN: &str = "arn:aws:iam::123456789012:role/my_object_store_persistence";

    #[test]
    fn test_display_store_with_all_fields_for_s3_persistence() {
        let response = ObjectStoreResponse {
            name: "my-store".to_string(),
            object_store_id: "os-5e6f7a8b".to_string(),
            pool_name: "my-pool".to_string(),
            pool_id: "osp-1a2b3c4d".to_string(),
            cache_ttl_millis: 123,
            persistence: ObjectStorePersistence::S3 {
                bucket: "my-bucket".to_string(),
                region: "us-east-1".to_string(),
                prefix: "prod".to_string(),
                role_arn: Some(ARN.to_string()),
            },
        };

        snapshot_settings().bind(|| insta::assert_snapshot!(response.to_string()));
    }

    #[test]
    fn test_display_store_with_fewest_fields_for_s3_persistence() {
        let response = ObjectStoreResponse {
            name: "my-store".to_string(),
            object_store_id: "os-5e6f7a8b".to_string(),
            pool_name: "my-pool".to_string(),
            pool_id: "osp-1a2b3c4d".to_string(),
            cache_ttl_millis: 123,
            persistence: ObjectStorePersistence::S3 {
                bucket: "my-bucket".to_string(),
                region: "us-east-1".to_string(),
                prefix: "".to_string(),
                role_arn: None,
            },
        };

        snapshot_settings().bind(|| insta::assert_snapshot!(response.to_string()));
    }

    #[test]
    fn test_display_store_with_no_persistence() {
        let response = ObjectStoreResponse {
            name: "my-store".to_string(),
            object_store_id: "os-5e6f7a8b".to_string(),
            pool_name: "my-pool".to_string(),
            pool_id: "osp-1a2b3c4d".to_string(),
            cache_ttl_millis: 123,
            persistence: ObjectStorePersistence::None,
        };

        snapshot_settings().bind(|| insta::assert_snapshot!(response.to_string()));
    }
}
