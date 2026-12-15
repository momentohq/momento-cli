use crate::commands::utils::{
    call_momento_http_api, call_momento_http_api_raw, CustomerMetricsConfig, MomentoHttpData,
    MomentoHttpResponse,
};
use crate::error::CliError;
use momento_cli_opts::{
    Bounds, CLUSTER_POOL_CREATE_ARGS_TEXT, CLUSTER_POOL_UPDATE_ARGS_TEXT,
    FLEX_POOL_CREATE_ARGS_TEXT, FLEX_POOL_UPDATE_ARGS_TEXT,
};

use http::Method;
use serde::{Deserialize, Serialize};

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

/// Cluster mode's share of each node's memory held back from data: a whole percent, or the
/// cell's default for the instance type. Serializes as `{"percent": 30}` or `"default"`.
#[derive(Debug, Clone, Copy, PartialEq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum ReservedMemoryPercent {
    Percent(u32),
    Default,
}

#[derive(Debug, Serialize, Deserialize)]
pub enum CapacityPoolProvisioning {
    #[serde(rename = "explicit")]
    Cluster {
        instance_type: String,
        shard_count: u32,
        replicas_per_shard: u32,
        zones: Vec<String>,
        #[serde(default, skip_serializing_if = "Option::is_none")]
        reserved_memory_percent: Option<ReservedMemoryPercent>,
    },
    #[serde(rename = "managed")]
    Flex(FlexProvisioning),
}

#[derive(Debug, Clone, Copy, PartialEq)]
pub enum CapacityPoolProvisioningMode {
    Cluster,
    Flex,
}

impl CapacityPoolProvisioning {
    pub fn mode(&self) -> CapacityPoolProvisioningMode {
        match self {
            CapacityPoolProvisioning::Cluster { .. } => CapacityPoolProvisioningMode::Cluster,
            CapacityPoolProvisioning::Flex(_) => CapacityPoolProvisioningMode::Flex,
        }
    }
}

#[derive(Debug, Serialize, Clone, PartialEq)]
#[serde(rename_all = "snake_case")]
pub enum CapacityFamilyUpdate {
    CellDefault,
    Name(String),
}

#[derive(Debug, Serialize, Clone)]
pub enum CapacityPoolProvisioningUpdate {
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
        #[serde(skip_serializing_if = "Option::is_none")]
        reserved_memory_percent: Option<ReservedMemoryPercent>,
    },
    #[serde(rename = "managed")]
    Flex {
        #[serde(skip_serializing_if = "Option::is_none")]
        capacity: Option<CapacityBounds>,
        #[serde(skip_serializing_if = "Option::is_none")]
        replication: Option<ReplicationBounds>,
        #[serde(skip_serializing_if = "Option::is_none")]
        family: Option<CapacityFamilyUpdate>,
        #[serde(skip_serializing_if = "Vec::is_empty")]
        zones: Vec<String>,
    },
}

#[derive(Debug, Serialize)]
pub struct CapacityPool {
    pub provisioning: CapacityPoolProvisioning,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub metrics_config: Option<CustomerMetricsConfig>,
}

#[derive(Debug, Serialize)]
pub struct CapacityPoolUpdate {
    pub provisioning: CapacityPoolProvisioningUpdate,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub metrics_config: Option<CustomerMetricsConfig>,
}

/// A single diagnostic, which the API sends as a one-entry object keyed by kind:
/// `{"insufficient_capacity": {"state": "active", ...}}`. The fields vary by kind,
/// so we keep them as raw JSON rather than modelling every variant.
#[derive(Debug, Serialize, Deserialize, PartialEq)]
#[serde(from = "serde_json::Value")]
pub enum CapacityPoolDiagnosticEntry {
    Parsed {
        kind: String,
        fields: serde_json::Map<String, serde_json::Value>,
    },
    Unparseable(serde_json::Value),
}

impl From<serde_json::Value> for CapacityPoolDiagnosticEntry {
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
pub struct CapacityPoolDiagnostics(pub Vec<CapacityPoolDiagnosticEntry>);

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

#[derive(Debug, Serialize, Deserialize)]
pub struct CapacityPoolResponse {
    pub name: String,
    #[serde(default)]
    pub pool_id: String,
    pub status: String,
    pub provisioning: CapacityPoolProvisioning,
    pub metrics_config: CustomerMetricsConfig,
    pub diagnostics: Option<CapacityPoolDiagnostics>,
    #[serde(flatten)]
    /// Flex-/managed-mode pools only
    pub allocation: FlexAllocation,
    #[serde(flatten)]
    pub extra_fields: serde_json::Map<String, serde_json::Value>,
}

impl CapacityPoolResponse {
    /// If provisioning bounds change, then target changes as needed on *next* reconciler tick.
    /// Until then, hide the target for clarity.
    pub fn hide_lagging_target(
        &mut self,
        provisioning_update: Option<CapacityPoolProvisioningUpdate>,
    ) {
        if let Some(CapacityPoolProvisioningUpdate::Flex {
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
pub struct ListCapacityPoolsResponse {
    pub capacity_pools: Vec<CapacityPoolResponse>,
}

#[derive(Debug, Serialize, Deserialize)]
pub struct CapacityFamilyResponse {
    pub name: String,
    pub is_default: bool,
    pub min_capacity_gib: u32,
    pub max_capacity_gib: u32,
    #[serde(flatten)]
    pub extra_fields: serde_json::Map<String, serde_json::Value>,
}

#[derive(Debug, Serialize, Deserialize)]
pub struct DiscoverFamiliesResponse {
    pub families: Vec<CapacityFamilyResponse>,
}

#[derive(Debug, Serialize, Deserialize)]
pub struct DiscoverInstanceTypesResponse {
    pub instance_types: Vec<String>,
}

#[derive(Debug, Serialize, Deserialize)]
#[expect(clippy::large_enum_variant, reason = "short-lived return value")]
#[serde(untagged)]
pub enum GetCapacityPoolResponse {
    CapacityPool(CapacityPoolResponse),
    Families(DiscoverFamiliesResponse),
    InstanceTypes(DiscoverInstanceTypesResponse),
}

/// The single, pinned `--replicas-per-shard` that's required by cluster-/explicit-mode provisioning.
fn pinned(bounds: Bounds) -> Result<u32, CliError> {
    (bounds.min == bounds.max)
        .then_some(bounds.min)
        .ok_or_else(|| {
            CliError::new(
                "cluster-mode pools take a single --replicas-per-shard (e.g. 2); \
                 ranges are for flex-mode pools",
            )
        })
}

pub fn determine_family_update(
    family_name: Option<String>,
    default_family: bool,
) -> Option<CapacityFamilyUpdate> {
    if default_family {
        Some(CapacityFamilyUpdate::CellDefault)
    } else {
        family_name.map(CapacityFamilyUpdate::Name)
    }
}

pub fn determine_reserved_memory_update(
    reserved_memory_percent: Option<u32>,
    default_reserved_memory: bool,
) -> Option<ReservedMemoryPercent> {
    if default_reserved_memory {
        Some(ReservedMemoryPercent::Default)
    } else {
        reserved_memory_percent.map(ReservedMemoryPercent::Percent)
    }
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
    reserved_memory_percent: Option<u32>,
) -> Result<CapacityPoolProvisioning, CliError> {
    let has_cluster_field =
        instance_type.is_some() || shard_count.is_some() || reserved_memory_percent.is_some();
    // `--family` alone still picks flex mode: it's optional there, but meaningless anywhere else.
    let has_flex_field = capacity_gib.is_some() || family.is_some();
    match (has_cluster_field, has_flex_field) {
        (true, false) => cluster_provisioning_create(
            instance_type,
            shard_count,
            replicas_per_shard,
            zones,
            reserved_memory_percent,
        ),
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
    reserved_memory_percent: Option<u32>,
) -> Result<CapacityPoolProvisioning, CliError> {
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
    Ok(CapacityPoolProvisioning::Cluster {
        instance_type,
        shard_count,
        replicas_per_shard: pinned(replicas_per_shard)?,
        zones,
        reserved_memory_percent: reserved_memory_percent.map(ReservedMemoryPercent::Percent),
    })
}

fn flex_provisioning_create(
    capacity_gib: Option<Bounds>,
    replicas_per_shard: Bounds,
    family: Option<String>,
    zones: Vec<String>,
) -> Result<CapacityPoolProvisioning, CliError> {
    let capacity = capacity_gib.ok_or_else(|| create_args_error("Missing --capacity-gib."))?;
    Ok(CapacityPoolProvisioning::Flex(FlexProvisioning {
        capacity: CapacityBounds::from(capacity),
        replication: ReplicationBounds::from(replicas_per_shard),
        family,
        zones,
    }))
}

#[allow(clippy::too_many_arguments)]
pub fn determine_provisioning_update(
    mode: CapacityPoolProvisioningMode,
    instance_type: Option<String>,
    shard_count: Option<u32>,
    replicas_per_shard: Option<Bounds>,
    capacity_gib: Option<Bounds>,
    family: Option<CapacityFamilyUpdate>,
    zones: Vec<String>,
    reserved_memory_percent: Option<ReservedMemoryPercent>,
) -> Result<Option<CapacityPoolProvisioningUpdate>, CliError> {
    let has_cluster_field =
        instance_type.is_some() || shard_count.is_some() || reserved_memory_percent.is_some();
    let has_flex_field = capacity_gib.is_some() || family.is_some();
    let has_ambiguous_field = replicas_per_shard.is_some() || !zones.is_empty();
    if !has_cluster_field && !has_flex_field && !has_ambiguous_field {
        return Ok(None);
    }
    let update = match mode {
        CapacityPoolProvisioningMode::Cluster if !has_flex_field => {
            let replicas_per_shard = replicas_per_shard.map(pinned).transpose()?;
            CapacityPoolProvisioningUpdate::Cluster {
                instance_type,
                shard_count,
                replicas_per_shard,
                zones,
                reserved_memory_percent,
            }
        }
        CapacityPoolProvisioningMode::Flex if !has_cluster_field => {
            CapacityPoolProvisioningUpdate::Flex {
                capacity: capacity_gib.map(CapacityBounds::from),
                replication: replicas_per_shard.map(ReplicationBounds::from),
                family,
                zones,
            }
        }
        CapacityPoolProvisioningMode::Cluster => {
            return Err(CliError::new(format!(
                "Conflicting arguments: This is a cluster-mode pool, but --capacity-gib and --(default-)family are only for flex-mode pools.\n\n\
                 For a cluster-mode pool, update one or more of:\n{CLUSTER_POOL_UPDATE_ARGS_TEXT}",
            )));
        }
        CapacityPoolProvisioningMode::Flex => {
            return Err(CliError::new(format!(
                "Conflicting arguments: This is a flex-mode pool, but --instance-type, --shard-count, --reserved-memory-percent and --default-reserved-memory are only for cluster-mode pools.\n\n\
                 For a flex-mode pool, specify one or more of:\n{FLEX_POOL_UPDATE_ARGS_TEXT}",
            )));
        }
    };
    Ok(Some(update))
}

fn build_request_url(endpoint: String) -> String {
    format!("{endpoint}/capacity_pool")
}

fn build_discover_request_url(endpoint: String, what: &str) -> String {
    format!("{endpoint}/discover/capacity_pool/{what}")
}

pub fn build_pool_update_body(
    provisioning_mode: CapacityPoolProvisioningMode,
    provisioning_update: Option<CapacityPoolProvisioningUpdate>,
    metrics_config: Option<CustomerMetricsConfig>,
) -> Result<serde_json::Value, CliError> {
    let update = match (provisioning_update, &metrics_config) {
        (Some(provisioning_update), _) => CapacityPoolUpdate {
            metrics_config,
            provisioning: provisioning_update,
        },
        (None, Some(_)) => CapacityPoolUpdate {
            metrics_config,
            // Server requires at least an empty "provisioning": { "my_mode": {} }
            provisioning: match provisioning_mode {
                CapacityPoolProvisioningMode::Cluster => CapacityPoolProvisioningUpdate::Cluster {
                    reserved_memory_percent: None,
                    instance_type: None,
                    shard_count: None,
                    replicas_per_shard: None,
                    zones: vec![],
                },
                CapacityPoolProvisioningMode::Flex => CapacityPoolProvisioningUpdate::Flex {
                    capacity: None,
                    replication: None,
                    family: None,
                    zones: vec![],
                },
            },
        },
        (None, None) => return Err(missing_pool_update_args()),
    };
    Ok(serde_json::to_value(update)?)
}

pub fn missing_pool_update_args() -> CliError {
    CliError::new(format!(
        "Missing argument(s).\n\n\
         For a cluster-mode pool, specify one or more of:\n{CLUSTER_POOL_UPDATE_ARGS_TEXT}\n\n\
         For a flex-mode pool, specify one or more of:\n{FLEX_POOL_UPDATE_ARGS_TEXT}\n\n\
         For either pool mode, you can also configure metrics:\
         \n--metrics-iam-role (and --metrics-aws-region or --default-metrics-aws-region)\n--disable-metrics\n--remove-metrics-config"
    ))
}

pub async fn call_pool_api(
    method: Method,
    endpoint: String,
    auth_token: String,
    pool_name: String,
    data: Option<serde_json::Value>,
) -> Result<MomentoHttpResponse<CapacityPoolResponse>, CliError> {
    let url = build_request_url(endpoint);
    call_momento_http_api(
        method,
        format!("{url}/{pool_name}"),
        auth_token,
        None,
        data.map(MomentoHttpData::Json),
    )
    .await
}

pub async fn call_pool_get_api(
    endpoint: String,
    auth_token: String,
    pool_name: String,
    data: Option<serde_json::Value>,
) -> Result<MomentoHttpResponse<CapacityPoolResponse>, CliError> {
    let url = build_request_url(endpoint);
    match call_momento_http_api::<GetCapacityPoolResponse>(
        Method::GET,
        format!("{url}/{pool_name}"),
        auth_token,
        None,
        data.map(MomentoHttpData::Json),
    )
    .await? {
        MomentoHttpResponse::Parsed(response) => match response {
            GetCapacityPoolResponse::CapacityPool(pool) => Ok(MomentoHttpResponse::Parsed(pool)),
            // Server's old static routes for families, instance types, etc. overlap with the /<name> routes,
            // so handle if those static routes respond:
            GetCapacityPoolResponse::Families(_) => Err(CliError::new("'families' is not a valid capacity pool name. Do you mean `momento pool discover families`?")),
            GetCapacityPoolResponse::InstanceTypes(_) => Err(CliError::new("'instance_types' is not a valid capacity pool name. Do you mean `momento pool discover instance-types`?")),
        }
        MomentoHttpResponse::Unparseable(response_text) => Ok(MomentoHttpResponse::Unparseable(response_text))
    }
}

pub async fn call_pool_delete_api(
    endpoint: String,
    auth_token: String,
    pool_name: String,
) -> Result<String, CliError> {
    let url = build_request_url(endpoint);
    call_momento_http_api_raw(
        Method::DELETE,
        format!("{url}/{pool_name}"),
        auth_token,
        None,
        None,
    )
    .await
}

pub async fn call_pool_list_api(
    endpoint: String,
    auth_token: String,
) -> Result<MomentoHttpResponse<ListCapacityPoolsResponse>, CliError> {
    let url = build_request_url(endpoint);
    call_momento_http_api(Method::GET, url, auth_token, None, None).await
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
pub mod test_utils {
    pub fn field_map<const N: usize>(
        pairs: [(&str, serde_json::Value); N],
    ) -> serde_json::Map<String, serde_json::Value> {
        pairs
            .into_iter()
            .map(|(name, value)| (name.to_string(), value))
            .collect()
    }
}

#[cfg(test)]
mod tests {
    use super::test_utils::*;
    use super::*;

    use serde_json::json;

    fn parse_diagnostic(json: &str) -> CapacityPoolDiagnosticEntry {
        serde_json::from_str(json).expect("should parse diagnostic")
    }

    fn parse_pool(json: &str) -> CapacityPoolResponse {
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
            None,
        )
        .expect("cluster-mode args should provision");

        let CapacityPoolProvisioning::Cluster {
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
    fn test_determine_provisioning_create_in_cluster_mode_with_reserved_memory() {
        let provisioning = determine_provisioning_create(
            Some("r7g.xlarge".to_string()),
            Some(3),
            bounds(2, 2),
            None,
            None,
            strings(["use1-az1"]),
            Some(30),
        )
        .expect("cluster-mode args with reserved memory should provision");

        let CapacityPoolProvisioning::Cluster {
            reserved_memory_percent,
            ..
        } = provisioning
        else {
            panic!("expected cluster-mode provisioning, got {provisioning:?}");
        };
        assert_eq!(
            Some(ReservedMemoryPercent::Percent(30)),
            reserved_memory_percent
        );
    }

    #[test]
    fn test_determine_provisioning_create_rejects_reserved_memory_in_flex_mode() {
        for (capacity_gib, family) in [
            (Some(bounds(100, 500)), None),
            (Some(bounds(100, 500)), Some("foo_bar".to_string())),
        ] {
            let case = format!("capacity_gib={capacity_gib:?} family={family:?}");
            let err = determine_provisioning_create(
                None,
                None,
                bounds(1, 3),
                capacity_gib,
                family,
                strings(["use1-az1"]),
                Some(30),
            )
            .expect_err(&format!(
                "{case} with --reserved-memory-percent should be rejected"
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
    fn test_determine_provisioning_create_with_all_fields_in_flex_mode() {
        let provisioning = determine_provisioning_create(
            None,
            None,
            bounds(1, 3),
            Some(bounds(100, 500)),
            Some("foo_bar".to_string()),
            strings(["use1-az1"]),
            None,
        )
        .expect("flex-mode args should provision");

        let CapacityPoolProvisioning::Flex(flex) = provisioning else {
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
            None,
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
            None,
        )
        .expect("flex-mode args should provision, even without family");

        let CapacityPoolProvisioning::Flex(flex) = provisioning else {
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
            None,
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
            None,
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
            None,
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
                None,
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
            None,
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
            CapacityPoolProvisioningMode::Cluster,
            None,
            Some(5),
            None,
            None,
            None,
            vec![],
            None,
        )
        .expect("a single cluster-mode field should be a valid update");

        let Some(CapacityPoolProvisioningUpdate::Cluster {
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
            CapacityPoolProvisioningMode::Cluster,
            Some("r7g.xlarge".to_string()),
            Some(3),
            Some(bounds(2, 2)),
            None,
            None,
            strings(["use1-az1", "use1-az2"]),
            None,
        )
        .expect("all cluster-mode fields should be a valid update");

        let Some(CapacityPoolProvisioningUpdate::Cluster {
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
    fn test_determine_reserved_memory_update() {
        assert_eq!(None, determine_reserved_memory_update(None, false));
        assert_eq!(
            Some(ReservedMemoryPercent::Percent(30)),
            determine_reserved_memory_update(Some(30), false)
        );
        assert_eq!(
            Some(ReservedMemoryPercent::Default),
            determine_reserved_memory_update(None, true)
        );
    }

    #[test]
    fn test_determine_provisioning_update_in_cluster_mode_with_only_reserved_memory() {
        for reserved in [
            ReservedMemoryPercent::Percent(30),
            ReservedMemoryPercent::Default,
        ] {
            let update = determine_provisioning_update(
                CapacityPoolProvisioningMode::Cluster,
                None,
                None,
                None,
                None,
                None,
                vec![],
                Some(reserved),
            )
            .expect("a reserved-memory-only update should be valid in cluster mode");
            let Some(CapacityPoolProvisioningUpdate::Cluster {
                reserved_memory_percent,
                ..
            }) = update
            else {
                panic!("expected a cluster-mode update, got {update:?}");
            };
            assert_eq!(Some(reserved), reserved_memory_percent);
        }
    }

    #[test]
    fn test_determine_provisioning_update_rejects_reserved_memory_in_flex_mode() {
        let err = determine_provisioning_update(
            CapacityPoolProvisioningMode::Flex,
            None,
            None,
            None,
            None,
            None,
            vec![],
            Some(ReservedMemoryPercent::Default),
        )
        .expect_err("reserved memory should be rejected in flex mode");

        assert_reason(&err, "Conflicting arg");
        assert!(
            err.msg.contains("--default-reserved-memory"),
            "error should name the flag, got: {}",
            err.msg
        );
    }

    #[test]
    fn test_determine_provisioning_update_in_flex_mode_with_one_field() {
        let update = determine_provisioning_update(
            CapacityPoolProvisioningMode::Flex,
            None,
            None,
            None,
            Some(bounds(100, 500)),
            None,
            vec![],
            None,
        )
        .expect("a single flex-mode field should be a valid update");

        let Some(CapacityPoolProvisioningUpdate::Flex {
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
            CapacityPoolProvisioningMode::Flex,
            None,
            None,
            Some(bounds(1, 3)),
            Some(bounds(100, 500)),
            Some(CapacityFamilyUpdate::Name("foo_bar".to_string())),
            strings(["use1-az1"]),
            None,
        )
        .expect("all flex-mode fields should be a valid update");

        let Some(CapacityPoolProvisioningUpdate::Flex {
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
        assert_eq!(
            Some(CapacityFamilyUpdate::Name("foo_bar".to_string())),
            family
        );
        assert_eq!(strings(["use1-az1"]), zones);
    }

    #[test]
    fn test_determine_provisioning_update_with_only_zones() {
        let zones = strings(["use1-az1", "use1-az2"]);

        let update = determine_provisioning_update(
            CapacityPoolProvisioningMode::Cluster,
            None,
            None,
            None,
            None,
            None,
            zones.clone(),
            None,
        )
        .expect("a zones-only update should be valid in cluster mode");
        let Some(CapacityPoolProvisioningUpdate::Cluster { zones: got, .. }) = update else {
            panic!("expected a cluster-mode update, got {update:?}");
        };
        assert_eq!(zones, got);

        let update = determine_provisioning_update(
            CapacityPoolProvisioningMode::Flex,
            None,
            None,
            None,
            None,
            None,
            zones.clone(),
            None,
        )
        .expect("a zones-only update should be valid in flex mode");
        let Some(CapacityPoolProvisioningUpdate::Flex { zones: got, .. }) = update else {
            panic!("expected a flex-mode update, got {update:?}");
        };
        assert_eq!(zones, got);
    }

    #[test]
    fn test_determine_provisioning_update_with_only_replication() {
        let update = determine_provisioning_update(
            CapacityPoolProvisioningMode::Cluster,
            None,
            None,
            Some(bounds(2, 2)),
            None,
            None,
            vec![],
            None,
        )
        .expect("a replicas-only update should be valid in cluster mode");
        let Some(CapacityPoolProvisioningUpdate::Cluster {
            replicas_per_shard, ..
        }) = update
        else {
            panic!("expected a cluster-mode update, got {update:?}");
        };
        assert_eq!(Some(2), replicas_per_shard);

        let update = determine_provisioning_update(
            CapacityPoolProvisioningMode::Flex,
            None,
            None,
            Some(bounds(1, 3)),
            None,
            None,
            vec![],
            None,
        )
        .expect("a replicas-only update should be valid in flex mode");
        let Some(CapacityPoolProvisioningUpdate::Flex { replication, .. }) = update else {
            panic!("expected a flex-mode update, got {update:?}");
        };
        let replication = replication.expect("replication should be updated");
        assert_eq!(1, replication.min_replicas_per_shard);
        assert_eq!(3, replication.max_replicas_per_shard);
    }

    #[test]
    fn test_determine_provisioning_update_with_no_fields() {
        let update = determine_provisioning_update(
            CapacityPoolProvisioningMode::Cluster,
            None,
            None,
            None,
            None,
            None,
            vec![],
            None,
        )
        .expect("a cluster-mode update with no fields should return");
        assert!(update.is_none());

        let update = determine_provisioning_update(
            CapacityPoolProvisioningMode::Flex,
            None,
            None,
            None,
            None,
            None,
            vec![],
            None,
        )
        .expect("a flex-mode update with no fields should return");
        assert!(update.is_none());
    }

    #[test]
    fn test_determine_provisioning_update_rejects_flex_fields_in_cluster_mode() {
        for (capacity_gib, family) in [
            (Some(bounds(100, 500)), None),
            (
                None,
                Some(CapacityFamilyUpdate::Name("foo_bar".to_string())),
            ),
            (
                Some(bounds(100, 500)),
                Some(CapacityFamilyUpdate::Name("foo_bar".to_string())),
            ),
        ] {
            let case = format!("capacity_gib={capacity_gib:?} family={family:?}");
            let err = determine_provisioning_update(
                CapacityPoolProvisioningMode::Cluster,
                None,
                None,
                None,
                capacity_gib,
                family,
                vec![],
                None,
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
                CapacityPoolProvisioningMode::Flex,
                instance_type,
                shard_count,
                None,
                None,
                None,
                vec![],
                None,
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
            CapacityPoolProvisioningMode::Cluster,
            CapacityPoolProvisioningMode::Flex,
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
                None,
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
            CapacityPoolProvisioningMode::Cluster,
            None,
            None,
            Some(bounds(1, 3)),
            None,
            None,
            vec![],
            None,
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
        let provisioning = CapacityPoolProvisioningUpdate::Flex {
            capacity: Some(CapacityBounds {
                min_gib: 32,
                max_gib: 128,
            }),
            replication: Some(ReplicationBounds {
                min_replicas_per_shard: 1,
                max_replicas_per_shard: 2,
            }),
            family: Some(CapacityFamilyUpdate::Name("foo_bar".to_string())),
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
        let provisioning = CapacityPoolProvisioning::Cluster {
            reserved_memory_percent: None,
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
        let update = CapacityPoolProvisioningUpdate::Flex {
            capacity: Some(CapacityBounds {
                min_gib: 32,
                max_gib: 128,
            }),
            replication: Some(ReplicationBounds {
                min_replicas_per_shard: 1,
                max_replicas_per_shard: 2,
            }),
            family: Some(CapacityFamilyUpdate::Name("foo_bar".to_string())),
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
        let update = CapacityPoolProvisioningUpdate::Cluster {
            reserved_memory_percent: None,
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
    fn test_serialize_provisioning_in_cluster_mode_with_reserved_memory() {
        let provisioning = CapacityPoolProvisioning::Cluster {
            instance_type: "r7g.xlarge".to_string(),
            shard_count: 3,
            replicas_per_shard: 1,
            zones: strings(["use1-az2"]),
            reserved_memory_percent: Some(ReservedMemoryPercent::Percent(30)),
        };

        assert_eq!(
            json!({
                "explicit": {
                    "instance_type": "r7g.xlarge",
                    "shard_count": 3,
                    "replicas_per_shard": 1,
                    "zones": ["use1-az2"],
                    "reserved_memory_percent": {"percent": 30}
                }
            }),
            serde_json::to_value(provisioning).expect("provisioning should serialize")
        );
    }

    #[test]
    fn test_serialize_provisioning_update_in_cluster_mode_with_default_reserved_memory() {
        let update = CapacityPoolProvisioningUpdate::Cluster {
            instance_type: None,
            shard_count: None,
            replicas_per_shard: None,
            zones: vec![],
            reserved_memory_percent: Some(ReservedMemoryPercent::Default),
        };

        assert_eq!(
            json!({ "explicit": { "reserved_memory_percent": "default" } }),
            serde_json::to_value(update).expect("provisioning update should serialize")
        );
    }

    #[test]
    fn test_serialize_provisioning_update_in_flex_mode_with_no_fields() {
        let update = CapacityPoolProvisioningUpdate::Flex {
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
        let update = CapacityPoolProvisioningUpdate::Cluster {
            reserved_memory_percent: None,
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

        let CapacityPoolDiagnosticEntry::Parsed { kind, fields } = diagnostic else {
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

        let CapacityPoolDiagnosticEntry::Parsed { fields, .. } = diagnostic else {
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

        let CapacityPoolDiagnosticEntry::Parsed { fields, .. } = diagnostic else {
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
                CapacityPoolDiagnosticEntry::Unparseable(want),
                diagnostic,
                "{json} should survive parsing as raw json, got {diagnostic:?}"
            );
        }
    }

    #[test]
    fn test_deserialize_diagnostics_with_both_recognized_and_unrecognized() {
        let diagnostics = serde_json::from_str::<CapacityPoolDiagnostics>(
            r#"[{"answer": 42}, {"stuck": {"state": "active"}}]"#,
        )
        .expect("should parse all diagnostics")
        .0;

        assert_eq!(
            vec![
                CapacityPoolDiagnosticEntry::Unparseable(json!({"answer": 42})),
                CapacityPoolDiagnosticEntry::Parsed {
                    kind: "stuck".to_string(),
                    fields: field_map([("state", json!("active"))]),
                }
            ],
            diagnostics
        );
    }

    #[test]
    fn test_deserialize_capacity_pool_in_flex_mode_with_all_fields() {
        let pool = parse_pool(
            r#"{
                "name": "hello world",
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
                "metrics_config": "inherit",
                "diagnostics": [{"stuck": {"state": "resolved"}}],
                "current_capacity_gib": 40,
                "current_replicas_per_shard": 2,
                "abc": {"X": "x", "Y": "y", "Z": "z"},
                "hello": "world",
                "answer": 42
            }"#,
        );

        assert_eq!("hello world", pool.name);
        assert_eq!("creating", pool.status);
        assert_eq!(CustomerMetricsConfig::Inherit, pool.metrics_config);

        let CapacityPoolProvisioning::Flex(provisioning) = &pool.provisioning else {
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
            vec![CapacityPoolDiagnosticEntry::Parsed {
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
    fn test_deserialize_capacity_pool_in_cluster_mode_with_all_fields() {
        let pool = parse_pool(
            r#"{
                "name": "hello world",
                "status": "creating",
                "provisioning": {
                    "explicit": {
                        "instance_type": "r7g.xlarge",
                        "shard_count": 3,
                        "replicas_per_shard": 1,
                        "zones": ["use1-az3", "use1-az4", "use1-az5"]
                    }
                },
                "metrics_config": {
                    "cloud_watch": {
                        "customer_iam_role": "arn:aws:iam::123456789012:my_momento_metrics"
                    }
                },
                "diagnostics": [{"stuck": {"state": "resolved"}}],
                "abc": {"X": "x", "Y": "y", "Z": "z"},
                "hello": "world",
                "answer": 42
            }"#,
        );

        assert_eq!("hello world", pool.name);
        assert_eq!("creating", pool.status);
        assert!(matches!(
            pool.metrics_config,
            CustomerMetricsConfig::CloudWatch { customer_iam_role: Some(role), region: None }
            if role == "arn:aws:iam::123456789012:my_momento_metrics"
        ));

        let CapacityPoolProvisioning::Cluster {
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
            vec![CapacityPoolDiagnosticEntry::Parsed {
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
    fn test_deserialize_capacity_pool_reserved_memory_arms() {
        for (json, want) in [
            (
                r#"{"percent": 30}"#,
                Some(ReservedMemoryPercent::Percent(30)),
            ),
            (r#""default""#, Some(ReservedMemoryPercent::Default)),
            ("null", None),
        ] {
            let pool = parse_pool(&format!(
                r#"{{
                    "name": "hello world",
                    "status": "active",
                    "provisioning": {{
                        "explicit": {{
                            "instance_type": "r7g.xlarge",
                            "shard_count": 3,
                            "replicas_per_shard": 1,
                            "zones": ["use1-az1"],
                            "reserved_memory_percent": {json}
                        }}
                    }},
                    "metrics_config": "disabled"
                }}"#
            ));

            let CapacityPoolProvisioning::Cluster {
                reserved_memory_percent,
                ..
            } = &pool.provisioning
            else {
                panic!(
                    "expected cluster-mode provisioning, got {:?}",
                    pool.provisioning
                );
            };
            assert_eq!(want, *reserved_memory_percent, "{json}");
        }
    }

    #[test]
    fn test_deserialize_capacity_pool_with_empty_diagnostics() {
        let pool = parse_pool(
            r#"{
                "name": "hello world",
                "status": "creating",
                "provisioning": {
                    "explicit": {
                        "instance_type": "r7g.xlarge",
                        "shard_count": 3,
                        "replicas_per_shard": 1,
                        "zones": ["use1-az1"]
                    }
                },
                "metrics_config": "disabled",
                "diagnostics": [],
                "abc": {"X": "x", "Y": "y", "Z": "z"},
                "hello": "world",
                "answer": 42
            }"#,
        );

        let CapacityPoolProvisioning::Cluster {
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
            Vec::<CapacityPoolDiagnosticEntry>::new(),
            pool.diagnostics.expect("should parse diagnostics").0,
        );
    }

    #[test]
    fn test_deserialize_capacity_pool_with_no_diagnostics() {
        let pool = parse_pool(
            r#"{
                "name": "hello world",
                "status": "creating",
                "provisioning": {
                    "explicit": {
                        "instance_type": "r7g.xlarge",
                        "shard_count": 3,
                        "replicas_per_shard": 1,
                        "zones": ["use1-az1"]
                    }
                },
                "metrics_config": "disabled",
                "abc": {"X": "x", "Y": "y", "Z": "z"},
                "hello": "world",
                "answer": 42
            }"#,
        );

        let CapacityPoolProvisioning::Cluster {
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
    fn test_deserialize_capacity_pool_with_no_additional_fields() {
        let pool = parse_pool(
            r#"{
                "name": "hello world",
                "status": "creating",
                "provisioning": {
                    "explicit": {
                        "instance_type": "r7g.xlarge",
                        "shard_count": 3,
                        "replicas_per_shard": 1,
                        "zones": ["use1-az1"]
                    }
                },
                "metrics_config": "disabled",
                "diagnostics": [{"stuck": {"state": "resolved"}}]
            }"#,
        );

        let CapacityPoolProvisioning::Cluster {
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
            vec![CapacityPoolDiagnosticEntry::Parsed {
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
