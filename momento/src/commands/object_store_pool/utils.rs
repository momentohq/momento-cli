use crate::error::CliError;
use crate::utils::{
    http::{
        call_momento_http_api, call_momento_http_api_raw, encode_path_segment, MomentoHttpData,
        MomentoHttpResponse,
    },
    pool::{
        pinned, CapacityBounds, FlexAllocation, FlexProvisioning, PoolDiagnostics,
        PoolFamilyResponse, PoolFamilyUpdate, ReplicationBounds,
    },
};
use momento_cli_opts::{
    object_store_pool::{
        CLUSTER_POOL_CREATE_ARGS_TEXT, CLUSTER_POOL_UPDATE_ARGS_TEXT, FLEX_POOL_CREATE_ARGS_TEXT,
        FLEX_POOL_UPDATE_ARGS_TEXT,
    },
    utils::Bounds,
};

use http::Method;
use serde::{Deserialize, Serialize};

#[derive(Debug, Serialize, Deserialize)]
pub enum ObjectStorePoolProvisioning {
    #[serde(rename = "explicit")]
    Cluster {
        instance_type: String,
        shard_count: u32,
        replicas_per_shard: u32,
        zones: Vec<String>,
    },
    #[serde(rename = "managed")]
    Flex(FlexProvisioning),
}

#[derive(Debug, Clone, Copy, PartialEq)]
pub enum ObjectStorePoolProvisioningMode {
    Cluster,
    Flex,
}

impl ObjectStorePoolProvisioning {
    pub fn mode(&self) -> ObjectStorePoolProvisioningMode {
        match self {
            ObjectStorePoolProvisioning::Cluster { .. } => ObjectStorePoolProvisioningMode::Cluster,
            ObjectStorePoolProvisioning::Flex(_) => ObjectStorePoolProvisioningMode::Flex,
        }
    }
}

#[derive(Debug, Serialize, Clone)]
pub enum ObjectStorePoolProvisioningUpdate {
    #[serde(rename = "explicit")]
    Cluster {
        #[serde(skip_serializing_if = "Option::is_none")]
        instance_type: Option<String>,
        #[serde(skip_serializing_if = "Option::is_none")]
        shard_count: Option<u32>,
        #[serde(skip_serializing_if = "Option::is_none")]
        replicas_per_shard: Option<u32>,
        #[serde(skip_serializing_if = "Vec::is_empty")]
        zones: Vec<String>,
    },
    #[serde(rename = "managed")]
    Flex {
        #[serde(skip_serializing_if = "Option::is_none")]
        capacity: Option<CapacityBounds>,
        #[serde(skip_serializing_if = "Option::is_none")]
        replication: Option<ReplicationBounds>,
        #[serde(skip_serializing_if = "Option::is_none")]
        family: Option<PoolFamilyUpdate>,
        #[serde(skip_serializing_if = "Vec::is_empty")]
        zones: Vec<String>,
    },
}

#[derive(Debug, Serialize)]
pub struct ObjectStorePool {
    pub provisioning: ObjectStorePoolProvisioning,
}

#[derive(Debug, Serialize)]
pub struct ObjectStorePoolUpdate {
    pub provisioning: ObjectStorePoolProvisioningUpdate,
}

#[derive(Debug, Serialize, Deserialize)]
pub struct ObjectStorePoolResponse {
    pub name: String,
    pub pool_id: String,
    pub status: String,
    pub provisioning: ObjectStorePoolProvisioning,
    pub diagnostics: Option<PoolDiagnostics>,
    #[serde(flatten)]
    /// Flex-/managed-mode pools only
    pub allocation: FlexAllocation,
    #[serde(flatten)]
    pub extra_fields: serde_json::Map<String, serde_json::Value>,
}

impl ObjectStorePoolResponse {
    /// If provisioning bounds change, then target changes as needed on *next* reconciler tick.
    /// Until then, hide the target for clarity.
    pub fn hide_lagging_target(
        &mut self,
        provisioning_update: Option<ObjectStorePoolProvisioningUpdate>,
    ) {
        if let Some(ObjectStorePoolProvisioningUpdate::Flex {
            capacity,
            replication,
            ..
        }) = provisioning_update
        {
            if capacity.is_some() {
                self.allocation.target_capacity_gib = None;
            }
            if replication.is_some() {
                self.allocation.target_replicas_per_shard = None;
            }
        }
    }
}

#[derive(Debug, Serialize, Deserialize)]
pub struct ListObjectStorePoolsResponse {
    pub object_store_pools: Vec<ObjectStorePoolResponse>,
}

#[derive(Debug, Serialize, Deserialize)]
pub struct DiscoverFamiliesResponse {
    pub families: Vec<PoolFamilyResponse>,
}

#[derive(Debug, Serialize, Deserialize)]
pub struct DiscoverInstanceTypesResponse {
    pub instance_types: Vec<String>,
}

/// A create-argument error, followed by what each mode needs.
fn create_args_error(reason: &str) -> CliError {
    CliError::new(format!(
        "{reason}\n\n\
         For a cluster-mode pool, specify all of:\n{CLUSTER_POOL_CREATE_ARGS_TEXT}\n\n\
         For a flex-mode pool, specify all of:\n{FLEX_POOL_CREATE_ARGS_TEXT}"
    ))
}

pub fn determine_provisioning_create(
    instance_type: Option<String>,
    shard_count: Option<u32>,
    replicas_per_shard: Bounds,
    capacity_gib: Option<Bounds>,
    family: Option<String>,
    zones: Vec<String>,
) -> Result<ObjectStorePoolProvisioning, CliError> {
    let has_cluster_field = instance_type.is_some() || shard_count.is_some();
    // `--family` alone still picks flex mode: it's optional there, but meaningless anywhere else.
    let has_flex_field = capacity_gib.is_some() || family.is_some();
    match (has_cluster_field, has_flex_field) {
        (true, false) => {
            cluster_provisioning_create(instance_type, shard_count, replicas_per_shard, zones)
        }
        (false, true) => flex_provisioning_create(capacity_gib, replicas_per_shard, family, zones),
        (true, true) => Err(create_args_error(
            "Conflicting arguments: cluster-mode and flex-mode arguments can't be combined.",
        )),
        (false, false) => Err(create_args_error("Missing argument(s).")),
    }
}

fn cluster_provisioning_create(
    instance_type: Option<String>,
    shard_count: Option<u32>,
    replicas_per_shard: Bounds,
    zones: Vec<String>,
) -> Result<ObjectStorePoolProvisioning, CliError> {
    let (instance_type, shard_count) = match (instance_type, shard_count) {
        (Some(instance_type), Some(shard_count)) => (instance_type, shard_count),
        (Some(_), None) => return Err(create_args_error("Missing --shard-count.")),
        (None, Some(_)) => return Err(create_args_error("Missing --instance-type.")),
        (None, None) => {
            return Err(create_args_error(
                "Missing --instance-type and --shard-count.",
            ))
        }
    };
    Ok(ObjectStorePoolProvisioning::Cluster {
        instance_type,
        shard_count,
        replicas_per_shard: pinned(replicas_per_shard)?,
        zones,
    })
}

fn flex_provisioning_create(
    capacity_gib: Option<Bounds>,
    replicas_per_shard: Bounds,
    family: Option<String>,
    zones: Vec<String>,
) -> Result<ObjectStorePoolProvisioning, CliError> {
    let capacity = capacity_gib.ok_or_else(|| create_args_error("Missing --capacity-gib."))?;
    Ok(ObjectStorePoolProvisioning::Flex(FlexProvisioning {
        capacity: CapacityBounds::from(capacity),
        replication: ReplicationBounds::from(replicas_per_shard),
        family,
        zones,
    }))
}

pub fn determine_provisioning_update(
    mode: ObjectStorePoolProvisioningMode,
    instance_type: Option<String>,
    shard_count: Option<u32>,
    replicas_per_shard: Option<Bounds>,
    capacity_gib: Option<Bounds>,
    family: Option<PoolFamilyUpdate>,
    zones: Vec<String>,
) -> Result<Option<ObjectStorePoolProvisioningUpdate>, CliError> {
    let has_cluster_field = instance_type.is_some() || shard_count.is_some();
    let has_flex_field = capacity_gib.is_some() || family.is_some();
    let has_ambiguous_field = replicas_per_shard.is_some() || !zones.is_empty();
    if !has_cluster_field && !has_flex_field && !has_ambiguous_field {
        return Ok(None);
    }
    let update = match mode {
        ObjectStorePoolProvisioningMode::Cluster if !has_flex_field => {
            let replicas_per_shard = replicas_per_shard.map(pinned).transpose()?;
            ObjectStorePoolProvisioningUpdate::Cluster {
                instance_type,
                shard_count,
                replicas_per_shard,
                zones,
            }
        }
        ObjectStorePoolProvisioningMode::Flex if !has_cluster_field => {
            ObjectStorePoolProvisioningUpdate::Flex {
                capacity: capacity_gib.map(CapacityBounds::from),
                replication: replicas_per_shard.map(ReplicationBounds::from),
                family,
                zones,
            }
        }
        ObjectStorePoolProvisioningMode::Cluster => {
            return Err(CliError::new(format!(
                "Conflicting arguments: This is a cluster-mode pool, but --capacity-gib and --(default-)family are only for flex-mode pools.\n\n\
                 For a cluster-mode pool, update one or more of:\n{CLUSTER_POOL_UPDATE_ARGS_TEXT}",
            )));
        }
        ObjectStorePoolProvisioningMode::Flex => {
            return Err(CliError::new(format!(
                "Conflicting arguments: This is a flex-mode pool, but --instance-type and --shard-count are only for cluster-mode pools.\n\n\
                 For a flex-mode pool, specify one or more of:\n{FLEX_POOL_UPDATE_ARGS_TEXT}",
            )));
        }
    };
    Ok(Some(update))
}

fn build_request_url(endpoint: String, pool_name: Option<String>) -> Result<String, CliError> {
    Ok(match pool_name {
        None => format!("{endpoint}/object_store_pool"),
        Some(name) => format!(
            "{endpoint}/object_store_pool/{}",
            encode_path_segment(&name)?
        ),
    })
}

fn build_discover_request_url(endpoint: String, what: &str) -> String {
    format!("{endpoint}/object_store_pool/{what}")
}

pub fn missing_pool_update_args() -> CliError {
    CliError::new(format!(
        "Missing argument(s).\n\n\
         For a cluster-mode pool, specify one or more of:\n{CLUSTER_POOL_UPDATE_ARGS_TEXT}\n\n\
         For a flex-mode pool, specify one or more of:\n{FLEX_POOL_UPDATE_ARGS_TEXT}"
    ))
}

pub async fn call_pool_api(
    method: Method,
    endpoint: String,
    auth_token: String,
    pool_name: String,
    data: Option<serde_json::Value>,
) -> Result<MomentoHttpResponse<ObjectStorePoolResponse>, CliError> {
    call_momento_http_api(
        method,
        build_request_url(endpoint, Some(pool_name))?,
        auth_token,
        None,
        data.map(MomentoHttpData::Json),
    )
    .await
}

pub async fn call_pool_delete_api(
    endpoint: String,
    auth_token: String,
    pool_name: String,
) -> Result<String, CliError> {
    call_momento_http_api_raw(
        Method::DELETE,
        build_request_url(endpoint, Some(pool_name))?,
        auth_token,
        None,
        None,
    )
    .await
}

pub async fn call_pool_list_api(
    endpoint: String,
    auth_token: String,
) -> Result<MomentoHttpResponse<ListObjectStorePoolsResponse>, CliError> {
    call_momento_http_api(
        Method::GET,
        build_request_url(endpoint, None)?,
        auth_token,
        None,
        None,
    )
    .await
}

pub async fn call_pool_families_api(
    endpoint: String,
    auth_token: String,
) -> Result<MomentoHttpResponse<DiscoverFamiliesResponse>, CliError> {
    call_momento_http_api(
        Method::GET,
        build_discover_request_url(endpoint, "families"),
        auth_token,
        None,
        None,
    )
    .await
}

pub async fn call_pool_instance_types_api(
    endpoint: String,
    auth_token: String,
) -> Result<MomentoHttpResponse<DiscoverInstanceTypesResponse>, CliError> {
    call_momento_http_api(
        Method::GET,
        build_discover_request_url(endpoint, "instance_types"),
        auth_token,
        None,
        None,
    )
    .await
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::utils::{pool::PoolDiagnosticEntry, test::field_map};

    use serde_json::json;

    #[test]
    fn test_build_request_url_encodes_pool_name() {
        assert_eq!(
            build_request_url(
                "https://api.example.com".to_string(),
                Some("a/b?c#d".to_string())
            )
            .expect("should be valid URL"),
            "https://api.example.com/object_store_pool/a%2Fb%3Fc%23d"
        );
    }

    fn parse_pool(json: &str) -> ObjectStorePoolResponse {
        serde_json::from_str(json).expect("should parse a capacity pool")
    }

    fn bounds(min: u32, max: u32) -> Bounds {
        Bounds { min, max }
    }

    fn strings<const N: usize>(values: [&str; N]) -> Vec<String> {
        values.into_iter().map(String::from).collect()
    }

    fn assert_reason(err: &CliError, want: &str) {
        assert_reason_for("", err, want);
    }

    fn assert_reason_for(test_case: &str, err: &CliError, want: &str) {
        // first line only; don't compare to full, standardized help text
        let reason = err.msg.lines().next().unwrap_or_default();
        assert!(
            reason.contains(want),
            "{}expected first line to contain {want:?}; full message:\n{}",
            if !test_case.is_empty() {
                format!("{test_case}: ")
            } else {
                "".to_string()
            },
            err.msg
        );
    }

    // determine_provisioning_create //

    #[test]
    fn test_determine_provisioning_create_in_cluster_mode() {
        let provisioning = determine_provisioning_create(
            Some("r7g.xlarge".to_string()),
            Some(3),
            bounds(2, 2),
            None,
            None,
            strings(["use1-az1", "use1-az2"]),
        )
        .expect("cluster-mode args should provision");

        let ObjectStorePoolProvisioning::Cluster {
            instance_type,
            shard_count,
            replicas_per_shard,
            zones,
            ..
        } = provisioning
        else {
            panic!("expected cluster-mode provisioning, got {provisioning:?}");
        };
        assert_eq!("r7g.xlarge", instance_type);
        assert_eq!(3, shard_count);
        assert_eq!(2, replicas_per_shard);
        assert_eq!(strings(["use1-az1", "use1-az2"]), zones);
    }

    #[test]
    fn test_determine_provisioning_create_with_all_fields_in_flex_mode() {
        let provisioning = determine_provisioning_create(
            None,
            None,
            bounds(1, 3),
            Some(bounds(100, 500)),
            Some("foo_bar".to_string()),
            strings(["use1-az1"]),
        )
        .expect("flex-mode args should provision");

        let ObjectStorePoolProvisioning::Flex(flex) = provisioning else {
            panic!("expected flex provisioning, got {provisioning:?}");
        };
        assert_eq!(100, flex.capacity.min_gib);
        assert_eq!(500, flex.capacity.max_gib);
        assert_eq!(1, flex.replication.min_replicas_per_shard);
        assert_eq!(3, flex.replication.max_replicas_per_shard);
        assert_eq!(Some("foo_bar".to_string()), flex.family);
        assert_eq!(strings(["use1-az1"]), flex.zones);
    }

    #[test]
    fn test_determine_provisioning_create_requires_capacity_in_flex_mode() {
        let err = determine_provisioning_create(
            None,
            None,
            bounds(1, 3),
            None,
            Some("foo_bar".to_string()),
            strings(["use1-az1"]),
        )
        .expect_err("--family without --capacity-gib should be rejected");
        assert_reason(&err, "Missing --capacity-gib");
    }

    #[test]
    fn test_determine_provisioning_create_with_fewest_fields_in_flex_mode() {
        let provisioning = determine_provisioning_create(
            None,
            None,
            bounds(1, 3),
            Some(bounds(100, 500)),
            None, // `--family` is optional / has a server default
            strings(["use1-az1"]),
        )
        .expect("flex-mode args should provision, even without family");

        let ObjectStorePoolProvisioning::Flex(flex) = provisioning else {
            panic!("expected flex provisioning, got {provisioning:?}");
        };
        assert_eq!(100, flex.capacity.min_gib);
        assert_eq!(500, flex.capacity.max_gib);
        assert_eq!(1, flex.replication.min_replicas_per_shard);
        assert_eq!(3, flex.replication.max_replicas_per_shard);
        assert!(flex.family.is_none());
        assert_eq!(strings(["use1-az1"]), flex.zones);
    }

    #[test]
    fn test_determine_provisioning_create_requires_all_fields_in_cluster_mode() {
        let err = determine_provisioning_create(
            Some("r7g.xlarge".to_string()),
            None,
            bounds(2, 2),
            None,
            None,
            strings(["use1-az1"]),
        )
        .expect_err("--instance-type without --shard-count should be rejected");
        assert_reason(&err, "Missing --shard-count");

        let err = determine_provisioning_create(
            None,
            Some(3),
            bounds(2, 2),
            None,
            None,
            strings(["use1-az1"]),
        )
        .expect_err("--shard-count without --instance-type should be rejected");
        assert_reason(&err, "Missing --instance-type");
    }

    #[test]
    fn test_determine_provisioning_create_requires_mode() {
        let err = determine_provisioning_create(
            None,
            None,
            bounds(2, 2),
            None,
            None,
            strings(["use1-az1"]),
        )
        .expect_err("no mode args at all should be rejected");

        assert_reason(&err, "Missing arg");
        assert!(
            err.msg.contains("cluster") && err.msg.contains("flex"),
            "error should name both modes, got: {}",
            err.msg
        );
    }

    #[test]
    fn test_determine_provisioning_create_rejects_conflicting_fields() {
        let some_instance = Some("r7g.xlarge".to_string());
        let some_shards = Some(3);
        let some_capacity = Some(bounds(100, 500));
        let some_family = Some("foo_bar".to_string());
        for ((instance_type, shard_count), (capacity_gib, family)) in [
            ((some_instance.clone(), None), (some_capacity, None)),
            (
                (some_instance.clone(), some_shards),
                (None, some_family.clone()),
            ),
            ((None, some_shards), (some_capacity, some_family.clone())),
            ((some_instance, some_shards), (some_capacity, some_family)),
        ] {
            let case = format!("instance_type={instance_type:?} shard_count={shard_count:?}");
            let err = determine_provisioning_create(
                instance_type,
                shard_count,
                bounds(2, 2),
                capacity_gib,
                family,
                strings(["use1-az1"]),
            )
            .expect_err(&format!("{case} with --capacity-gib should be rejected"));

            assert_reason_for(&case, &err, "Conflicting arg");
            assert!(
                err.msg.contains("mode"),
                "error should mention field(s) not matching mode, got: {}",
                err.msg
            );
        }
    }

    #[test]
    fn test_determine_provisioning_create_requires_pinned_replication_in_cluster_mode() {
        let err = determine_provisioning_create(
            Some("r7g.xlarge".to_string()),
            Some(3),
            bounds(1, 3),
            None,
            None,
            strings(["use1-az1"]),
        )
        .expect_err("a replication range should be rejected in cluster mode");

        assert!(
            err.msg.contains("--replicas-per-shard") && err.msg.contains("mode"),
            "error should ask for a pinned --replicas-per-shard in this mode, got: {}",
            err.msg
        );
    }

    // determine_provisioning_update //

    #[test]
    fn test_determine_provisioning_update_in_cluster_mode_with_one_field() {
        let update = determine_provisioning_update(
            ObjectStorePoolProvisioningMode::Cluster,
            None,
            Some(5),
            None,
            None,
            None,
            vec![],
        )
        .expect("a single cluster-mode field should be a valid update");

        let Some(ObjectStorePoolProvisioningUpdate::Cluster {
            instance_type,
            shard_count,
            replicas_per_shard,
            zones,
            ..
        }) = update
        else {
            panic!("expected a cluster-mode update, got {update:?}");
        };
        assert_eq!(None, instance_type);
        assert_eq!(Some(5), shard_count);
        assert_eq!(None, replicas_per_shard);
        assert_eq!(Vec::<String>::new(), zones);
    }

    #[test]
    fn test_determine_provisioning_update_in_cluster_mode_with_all_fields() {
        let update = determine_provisioning_update(
            ObjectStorePoolProvisioningMode::Cluster,
            Some("r7g.xlarge".to_string()),
            Some(3),
            Some(bounds(2, 2)),
            None,
            None,
            strings(["use1-az1", "use1-az2"]),
        )
        .expect("all cluster-mode fields should be a valid update");

        let Some(ObjectStorePoolProvisioningUpdate::Cluster {
            instance_type,
            shard_count,
            replicas_per_shard,
            zones,
            ..
        }) = update
        else {
            panic!("expected a cluster-mode update, got {update:?}");
        };
        assert_eq!(Some("r7g.xlarge".to_string()), instance_type);
        assert_eq!(Some(3), shard_count);
        assert_eq!(Some(2), replicas_per_shard);
        assert_eq!(strings(["use1-az1", "use1-az2"]), zones);
    }

    #[test]
    fn test_determine_provisioning_update_in_flex_mode_with_one_field() {
        let update = determine_provisioning_update(
            ObjectStorePoolProvisioningMode::Flex,
            None,
            None,
            None,
            Some(bounds(100, 500)),
            None,
            vec![],
        )
        .expect("a single flex-mode field should be a valid update");

        let Some(ObjectStorePoolProvisioningUpdate::Flex {
            capacity,
            replication,
            family,
            zones,
        }) = update
        else {
            panic!("expected a flex-mode update, got {update:?}");
        };
        let capacity = capacity.expect("capacity should be updated");
        assert_eq!(100, capacity.min_gib);
        assert_eq!(500, capacity.max_gib);
        assert!(replication.is_none(), "replication should be unchanged");
        assert!(family.is_none(), "family should be unchanged");
        assert_eq!(Vec::<String>::new(), zones);
    }

    #[test]
    fn test_determine_provisioning_update_in_flex_mode_with_all_fields() {
        let update = determine_provisioning_update(
            ObjectStorePoolProvisioningMode::Flex,
            None,
            None,
            Some(bounds(1, 3)),
            Some(bounds(100, 500)),
            Some(PoolFamilyUpdate::Name("foo_bar".to_string())),
            strings(["use1-az1"]),
        )
        .expect("all flex-mode fields should be a valid update");

        let Some(ObjectStorePoolProvisioningUpdate::Flex {
            capacity,
            replication,
            family,
            zones,
        }) = update
        else {
            panic!("expected a flex-mode update, got {update:?}");
        };
        let capacity = capacity.expect("capacity should be updated");
        assert_eq!(100, capacity.min_gib);
        assert_eq!(500, capacity.max_gib);
        let replication = replication.expect("replication should be updated");
        assert_eq!(1, replication.min_replicas_per_shard);
        assert_eq!(3, replication.max_replicas_per_shard);
        assert_eq!(Some(PoolFamilyUpdate::Name("foo_bar".to_string())), family);
        assert_eq!(strings(["use1-az1"]), zones);
    }

    #[test]
    fn test_determine_provisioning_update_with_only_zones() {
        let zones = strings(["use1-az1", "use1-az2"]);

        let update = determine_provisioning_update(
            ObjectStorePoolProvisioningMode::Cluster,
            None,
            None,
            None,
            None,
            None,
            zones.clone(),
        )
        .expect("a zones-only update should be valid in cluster mode");
        let Some(ObjectStorePoolProvisioningUpdate::Cluster { zones: got, .. }) = update else {
            panic!("expected a cluster-mode update, got {update:?}");
        };
        assert_eq!(zones, got);

        let update = determine_provisioning_update(
            ObjectStorePoolProvisioningMode::Flex,
            None,
            None,
            None,
            None,
            None,
            zones.clone(),
        )
        .expect("a zones-only update should be valid in flex mode");
        let Some(ObjectStorePoolProvisioningUpdate::Flex { zones: got, .. }) = update else {
            panic!("expected a flex-mode update, got {update:?}");
        };
        assert_eq!(zones, got);
    }

    #[test]
    fn test_determine_provisioning_update_with_only_replication() {
        let update = determine_provisioning_update(
            ObjectStorePoolProvisioningMode::Cluster,
            None,
            None,
            Some(bounds(2, 2)),
            None,
            None,
            vec![],
        )
        .expect("a replicas-only update should be valid in cluster mode");
        let Some(ObjectStorePoolProvisioningUpdate::Cluster {
            replicas_per_shard, ..
        }) = update
        else {
            panic!("expected a cluster-mode update, got {update:?}");
        };
        assert_eq!(Some(2), replicas_per_shard);

        let update = determine_provisioning_update(
            ObjectStorePoolProvisioningMode::Flex,
            None,
            None,
            Some(bounds(1, 3)),
            None,
            None,
            vec![],
        )
        .expect("a replicas-only update should be valid in flex mode");
        let Some(ObjectStorePoolProvisioningUpdate::Flex { replication, .. }) = update else {
            panic!("expected a flex-mode update, got {update:?}");
        };
        let replication = replication.expect("replication should be updated");
        assert_eq!(1, replication.min_replicas_per_shard);
        assert_eq!(3, replication.max_replicas_per_shard);
    }

    #[test]
    fn test_determine_provisioning_update_with_no_fields() {
        let update = determine_provisioning_update(
            ObjectStorePoolProvisioningMode::Cluster,
            None,
            None,
            None,
            None,
            None,
            vec![],
        )
        .expect("a cluster-mode update with no fields should return");
        assert!(update.is_none());

        let update = determine_provisioning_update(
            ObjectStorePoolProvisioningMode::Flex,
            None,
            None,
            None,
            None,
            None,
            vec![],
        )
        .expect("a flex-mode update with no fields should return");
        assert!(update.is_none());
    }

    #[test]
    fn test_determine_provisioning_update_rejects_flex_fields_in_cluster_mode() {
        for (capacity_gib, family) in [
            (Some(bounds(100, 500)), None),
            (None, Some(PoolFamilyUpdate::Name("foo_bar".to_string()))),
            (
                Some(bounds(100, 500)),
                Some(PoolFamilyUpdate::Name("foo_bar".to_string())),
            ),
        ] {
            let case = format!("capacity_gib={capacity_gib:?} family={family:?}");
            let err = determine_provisioning_update(
                ObjectStorePoolProvisioningMode::Cluster,
                None,
                None,
                None,
                capacity_gib,
                family,
                vec![],
            )
            .expect_err(&format!("{case} should be rejected in cluster mode"));

            assert_reason_for(&case, &err, "Conflicting arg");
            assert!(
                err.msg.contains("mode"),
                "error should mention field(s) not matching mode, got: {}",
                err.msg
            );
        }
    }

    #[test]
    fn test_determine_provisioning_update_rejects_cluster_fields_in_flex_mode() {
        for (instance_type, shard_count) in [
            (Some("r7g.xlarge".to_string()), None),
            (None, Some(3)),
            (Some("r7g.xlarge".to_string()), Some(3)),
        ] {
            let case = format!("instance_type={instance_type:?} shard_count={shard_count:?}");
            let err = determine_provisioning_update(
                ObjectStorePoolProvisioningMode::Flex,
                instance_type,
                shard_count,
                None,
                None,
                None,
                vec![],
            )
            .expect_err(&format!("{case} should be rejected in flex mode"));

            assert_reason_for(&case, &err, "Conflicting arg");
            assert!(
                err.msg.contains("mode"),
                "error should mention field(s) not matching mode, got: {}",
                err.msg
            );
        }
    }

    #[test]
    fn test_determine_provisioning_update_rejects_conflicting_fields_in_either_mode() {
        for mode in [
            ObjectStorePoolProvisioningMode::Cluster,
            ObjectStorePoolProvisioningMode::Flex,
        ] {
            let case = format!("{mode:?} mode");
            let err = determine_provisioning_update(
                mode,
                None,
                Some(3),
                None,
                Some(bounds(100, 500)),
                None,
                vec![],
            )
            .expect_err(&format!(
                "{case}: cluster-mode and flex-mode fields together should be rejected"
            ));

            assert_reason_for(&case, &err, "Conflicting arg");
            assert!(
                err.msg.contains("mode"),
                "error should mention field(s) not matching mode, got: {}",
                err.msg
            );
        }
    }

    #[test]
    fn test_determine_provisioning_update_requires_pinned_replication_in_cluster_mode() {
        let err = determine_provisioning_update(
            ObjectStorePoolProvisioningMode::Cluster,
            None,
            None,
            Some(bounds(1, 3)),
            None,
            None,
            vec![],
        )
        .expect_err("a replication range should be rejected in cluster mode");

        assert!(
            err.msg.contains("--replicas-per-shard") && err.msg.contains("mode"),
            "error should ask for a pinned --replicas-per-shard in this mode, got: {}",
            err.msg
        );
    }

    // Serialization //

    #[test]
    fn test_serialize_provisioning_create_in_flex_mode() {
        let provisioning = ObjectStorePoolProvisioning::Flex(FlexProvisioning {
            capacity: CapacityBounds {
                min_gib: 32,
                max_gib: 128,
            },
            replication: ReplicationBounds {
                min_replicas_per_shard: 1,
                max_replicas_per_shard: 2,
            },
            family: Some("foo_bar".to_string()),
            zones: strings(["use1-az1"]),
        });

        assert_eq!(
            json!({
                "managed": {
                    "capacity": {"min_gib": 32, "max_gib": 128},
                    "replication": {
                        "min_replicas_per_shard": 1,
                        "max_replicas_per_shard": 2
                    },
                    "family": "foo_bar",
                    "zones": ["use1-az1"]
                }
            }),
            serde_json::to_value(provisioning).expect("provisioning should serialize")
        )
    }

    #[test]
    fn test_serialize_provisioning_update_in_flex_mode() {
        let provisioning = ObjectStorePoolProvisioningUpdate::Flex {
            capacity: Some(CapacityBounds {
                min_gib: 32,
                max_gib: 128,
            }),
            replication: Some(ReplicationBounds {
                min_replicas_per_shard: 1,
                max_replicas_per_shard: 2,
            }),
            family: Some(PoolFamilyUpdate::Name("foo_bar".to_string())),
            zones: strings(["use1-az1"]),
        };

        assert_eq!(
            json!({
                "managed": {
                    "capacity": {"min_gib": 32, "max_gib": 128},
                    "replication": {
                        "min_replicas_per_shard": 1,
                        "max_replicas_per_shard": 2
                    },
                    "family": {"name": "foo_bar"},
                    "zones": ["use1-az1"]
                }
            }),
            serde_json::to_value(provisioning).expect("provisioning should serialize")
        )
    }

    #[test]
    fn test_serialize_provisioning_in_cluster_mode() {
        let provisioning = ObjectStorePoolProvisioning::Cluster {
            instance_type: "r7g.xlarge".to_string(),
            shard_count: 3,
            replicas_per_shard: 1,
            zones: strings(["use1-az2", "use1-az3"]),
        };

        assert_eq!(
            json!({
                "explicit": {
                    "instance_type": "r7g.xlarge",
                    "shard_count": 3,
                    "replicas_per_shard": 1,
                    "zones": ["use1-az2", "use1-az3"]
                }
            }),
            serde_json::to_value(provisioning).expect("provisioning should serialize")
        );
    }

    #[test]
    fn test_serialize_provisioning_update_in_flex_mode_with_all_fields() {
        let update = ObjectStorePoolProvisioningUpdate::Flex {
            capacity: Some(CapacityBounds {
                min_gib: 32,
                max_gib: 128,
            }),
            replication: Some(ReplicationBounds {
                min_replicas_per_shard: 1,
                max_replicas_per_shard: 2,
            }),
            family: Some(PoolFamilyUpdate::Name("foo_bar".to_string())),
            zones: strings(["use1-az1"]),
        };

        assert_eq!(
            json!({
                "managed": {
                    "capacity": {"min_gib": 32, "max_gib": 128},
                    "replication": {
                        "min_replicas_per_shard": 1,
                        "max_replicas_per_shard": 2
                    },
                    "family": {"name": "foo_bar"},
                    "zones": ["use1-az1"]
                }
            }),
            serde_json::to_value(update).expect("provisioning update should serialize")
        )
    }

    #[test]
    fn test_serialize_provisioning_update_in_cluster_mode_with_all_fields() {
        let update = ObjectStorePoolProvisioningUpdate::Cluster {
            instance_type: Some("r7g.xlarge".to_string()),
            shard_count: Some(3),
            replicas_per_shard: Some(1),
            zones: strings(["use1-az2", "use1-az3"]),
        };

        assert_eq!(
            json!({
                "explicit": {
                    "instance_type": "r7g.xlarge",
                    "shard_count": 3,
                    "replicas_per_shard": 1,
                    "zones": ["use1-az2", "use1-az3"]
                }
            }),
            serde_json::to_value(update).expect("provisioning update should serialize")
        );
    }

    #[test]
    fn test_serialize_provisioning_update_in_flex_mode_with_no_fields() {
        let update = ObjectStorePoolProvisioningUpdate::Flex {
            capacity: None,
            replication: None,
            family: None,
            // Must have at least 1 availability zone, so [] is treated as No Update
            zones: vec![],
        };

        assert_eq!(
            json!({ "managed": {} }),
            serde_json::to_value(update).expect("provisioning update should serialize")
        );
    }

    #[test]
    fn test_serialize_provisioning_update_in_cluster_mode_with_no_fields() {
        let update = ObjectStorePoolProvisioningUpdate::Cluster {
            instance_type: None,
            shard_count: None,
            replicas_per_shard: None,
            // Must have at least 1 availability zone, so [] is treated as No Update
            zones: vec![],
        };

        assert_eq!(
            json!({ "explicit": {} }),
            serde_json::to_value(update).expect("provisioning update should serialize")
        );
    }

    // Deserialization //

    #[test]
    fn test_deserialize_object_store_pool_in_flex_mode_with_all_fields() {
        let pool = parse_pool(
            r#"{
                "name": "my-pool",
                "pool_id": "osp-1a2b3c4d",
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
                "diagnostics": [{"stuck": {"state": "resolved"}}],
                "current_capacity_gib": 40,
                "current_replicas_per_shard": 2,
                "abc": {"X": "x", "Y": "y", "Z": "z"},
                "hello": "world",
                "answer": 42
            }"#,
        );

        assert_eq!("my-pool", pool.name);
        assert_eq!("osp-1a2b3c4d", pool.pool_id);
        assert_eq!("creating", pool.status);

        let ObjectStorePoolProvisioning::Flex(provisioning) = &pool.provisioning else {
            panic!("expected flex provisioning, got {:?}", pool.provisioning);
        };
        assert_eq!(32, provisioning.capacity.min_gib);
        assert_eq!(128, provisioning.capacity.max_gib);
        assert_eq!(1, provisioning.replication.min_replicas_per_shard);
        assert_eq!(2, provisioning.replication.max_replicas_per_shard);
        assert_eq!(Some("foo_bar".to_string()), provisioning.family);
        assert_eq!(vec!["use1-az1", "use1-az2"], provisioning.zones);
        assert_eq!(Some(40), pool.allocation.current_capacity_gib);
        assert_eq!(Some(2), pool.allocation.current_replicas_per_shard);

        assert_eq!(
            vec![PoolDiagnosticEntry::Parsed {
                kind: "stuck".to_string(),
                fields: field_map([("state", json!("resolved"))]),
            }],
            pool.diagnostics.expect("should parse diagnostics").0
        );

        assert_eq!(
            field_map([
                ("abc", json!({"X": "x", "Y": "y", "Z": "z"})),
                ("hello", json!("world")),
                ("answer", json!(42)),
            ]),
            pool.extra_fields
        );
        // Map equality ignores order, so check the order the API sent separately.
        assert_eq!(
            vec!["abc", "hello", "answer"],
            pool.extra_fields.keys().collect::<Vec<&String>>()
        );
    }

    #[test]
    fn test_deserialize_object_store_pool_in_cluster_mode_with_all_fields() {
        let pool = parse_pool(
            r#"{
                "name": "my-pool",
                "pool_id": "osp-1a2b3c4d",
                "status": "creating",
                "provisioning": {
                    "explicit": {
                        "instance_type": "r7g.xlarge",
                        "shard_count": 3,
                        "replicas_per_shard": 1,
                        "zones": ["use1-az3", "use1-az4", "use1-az5"]
                    }
                },
                "diagnostics": [{"stuck": {"state": "resolved"}}],
                "abc": {"X": "x", "Y": "y", "Z": "z"},
                "hello": "world",
                "answer": 42
            }"#,
        );

        assert_eq!("my-pool", pool.name);
        assert_eq!("osp-1a2b3c4d", pool.pool_id);
        assert_eq!("creating", pool.status);

        let ObjectStorePoolProvisioning::Cluster {
            instance_type,
            shard_count,
            replicas_per_shard,
            zones,
            ..
        } = &pool.provisioning
        else {
            panic!(
                "expected cluster-mode provisioning, got {:?}",
                pool.provisioning
            );
        };
        assert_eq!("r7g.xlarge", instance_type);
        assert_eq!(3, *shard_count);
        assert_eq!(1, *replicas_per_shard);
        assert_eq!(vec!["use1-az3", "use1-az4", "use1-az5"], *zones);
        assert_eq!(None, pool.allocation.current_capacity_gib);
        assert_eq!(None, pool.allocation.current_replicas_per_shard);

        assert_eq!(
            vec![PoolDiagnosticEntry::Parsed {
                kind: "stuck".to_string(),
                fields: field_map([("state", json!("resolved"))]),
            }],
            pool.diagnostics.expect("should parse diagnostics").0
        );

        assert_eq!(
            field_map([
                ("abc", json!({"X": "x", "Y": "y", "Z": "z"})),
                ("hello", json!("world")),
                ("answer", json!(42)),
            ]),
            pool.extra_fields
        );
        // Map equality ignores order, so check the order the API sent separately.
        assert_eq!(
            vec!["abc", "hello", "answer"],
            pool.extra_fields.keys().collect::<Vec<&String>>()
        );
    }

    #[test]
    fn test_deserialize_object_store_pool_with_empty_diagnostics() {
        let pool = parse_pool(
            r#"{
                "name": "my-pool",
                "pool_id": "osp-1a2b3c4d",
                "status": "creating",
                "provisioning": {
                    "explicit": {
                        "instance_type": "r7g.xlarge",
                        "shard_count": 3,
                        "replicas_per_shard": 1,
                        "zones": ["use1-az1"]
                    }
                },
                "diagnostics": [],
                "abc": {"X": "x", "Y": "y", "Z": "z"},
                "hello": "world",
                "answer": 42
            }"#,
        );

        let ObjectStorePoolProvisioning::Cluster {
            instance_type,
            shard_count,
            replicas_per_shard,
            zones,
            ..
        } = &pool.provisioning
        else {
            panic!(
                "expected cluster-mode provisioning, got {:?}",
                pool.provisioning
            );
        };
        assert_eq!("r7g.xlarge", instance_type);
        assert_eq!(&3, shard_count);
        assert_eq!(&1, replicas_per_shard);
        assert_eq!(&vec!["use1-az1".to_string()], zones);
        assert_eq!(None, pool.allocation.current_capacity_gib);
        assert_eq!(None, pool.allocation.current_replicas_per_shard);

        assert_eq!(
            field_map([
                ("abc", json!({"X": "x", "Y": "y", "Z": "z"})),
                ("hello", json!("world")),
                ("answer", json!(42)),
            ]),
            pool.extra_fields
        );

        // Properly includes *empty* diagnostics
        // (different from the API excluding the field entirely):
        assert_eq!(
            Vec::<PoolDiagnosticEntry>::new(),
            pool.diagnostics.expect("should parse diagnostics").0,
        );
    }

    #[test]
    fn test_deserialize_object_store_pool_with_no_diagnostics() {
        let pool = parse_pool(
            r#"{
                "name": "my-pool",
                "pool_id": "osp-1a2b3c4d",
                "status": "creating",
                "provisioning": {
                    "explicit": {
                        "instance_type": "r7g.xlarge",
                        "shard_count": 3,
                        "replicas_per_shard": 1,
                        "zones": ["use1-az1"]
                    }
                },
                "abc": {"X": "x", "Y": "y", "Z": "z"},
                "hello": "world",
                "answer": 42
            }"#,
        );

        let ObjectStorePoolProvisioning::Cluster {
            instance_type,
            shard_count,
            replicas_per_shard,
            zones,
            ..
        } = &pool.provisioning
        else {
            panic!(
                "expected cluster-mode provisioning, got {:?}",
                pool.provisioning
            );
        };
        assert_eq!("r7g.xlarge", instance_type);
        assert_eq!(&3, shard_count);
        assert_eq!(&1, replicas_per_shard);
        assert_eq!(&strings(["use1-az1"]), zones);
        assert_eq!(None, pool.allocation.current_capacity_gib);
        assert_eq!(None, pool.allocation.current_replicas_per_shard);

        assert_eq!(
            field_map([
                ("abc", json!({"X": "x", "Y": "y", "Z": "z"})),
                ("hello", json!("world")),
                ("answer", json!(42)),
            ]),
            pool.extra_fields
        );

        // Properly excludes diagnostics
        // (different from the API returning an empty field):
        assert!(
            pool.diagnostics.is_none(),
            "diagnostics should be None when excluded, got {:?}",
            pool.diagnostics
        );
    }

    #[test]
    fn test_deserialize_object_store_pool_with_no_additional_fields() {
        let pool = parse_pool(
            r#"{
                "name": "my-pool",
                "pool_id": "osp-1a2b3c4d",
                "status": "creating",
                "provisioning": {
                    "explicit": {
                        "instance_type": "r7g.xlarge",
                        "shard_count": 3,
                        "replicas_per_shard": 1,
                        "zones": ["use1-az1"]
                    }
                },
                "diagnostics": [{"stuck": {"state": "resolved"}}]
            }"#,
        );

        let ObjectStorePoolProvisioning::Cluster {
            instance_type,
            shard_count,
            replicas_per_shard,
            zones,
            ..
        } = &pool.provisioning
        else {
            panic!(
                "expected cluster-mode provisioning, got {:?}",
                pool.provisioning
            );
        };
        assert_eq!("r7g.xlarge", instance_type);
        assert_eq!(&3, shard_count);
        assert_eq!(&1, replicas_per_shard);
        assert_eq!(&strings(["use1-az1"]), zones);
        assert_eq!(None, pool.allocation.current_capacity_gib);
        assert_eq!(None, pool.allocation.current_replicas_per_shard);
        assert_eq!(
            vec![PoolDiagnosticEntry::Parsed {
                kind: "stuck".to_string(),
                fields: field_map([("state", json!("resolved"))]),
            }],
            pool.diagnostics.expect("should parse diagnostics").0
        );

        // Properly excludes optional fields:
        assert!(
            pool.extra_fields.is_empty(),
            "known fields should not land in extra_fields, got {:?}",
            pool.extra_fields
        );
    }
}
