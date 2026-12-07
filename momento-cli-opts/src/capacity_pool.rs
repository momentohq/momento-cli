use clap::Parser;
use clap::{builder::NonEmptyStringValueParser, value_parser};

use crate::utils::{parse_bounds, parse_positive_bounds, Bounds};

// For help text over in `momento` validation:
pub const CLUSTER_POOL_CREATE_ARGS_TEXT: &str =
    "--instance-type\n--shard-count\n--replicas-per-shard\n--zones\n(optionally:) --reserved-memory-percent";
pub const CLUSTER_POOL_UPDATE_ARGS_TEXT: &str =
    "--instance-type\n--shard-count\n--replicas-per-shard\n--zones\n--reserved-memory-percent or --default-reserved-memory";
pub const FLEX_POOL_CREATE_ARGS_TEXT: &str =
    "--capacity-gib\n--replicas-per-shard\n--zones\n(optionally:) --family";
pub const FLEX_POOL_UPDATE_ARGS_TEXT: &str =
    "--capacity-gib\n--replicas-per-shard\n--zones\n(optionally:) --family or --default-family";

fn validate_capacity_pool_name(s: &str) -> Result<String, String> {
    if s.is_empty() {
        return Err("pool name cannot be empty".to_string());
    }
    let api_paths = ["families", "instance_types", "metrics"];
    if api_paths.contains(&s) {
        // Gives a nicer error for e.g.:
        // `pool describe -n families` (GET /capacity_pool/families lists the available flex-mode families)
        // `pool create -n families` (405 Method Not Allowed)
        return Err(format!(
            "\"{s}\" is a reserved keyword and cannot be used as a capacity pool name"
        ));
    }
    Ok(s.to_string())
}

#[derive(Debug, Parser, Clone)]
pub enum CapacityPoolCommand {
    #[command(about = "Create a Momento capacity pool")]
    Create {
        #[arg(
            long,
            short = 'n',
            value_parser = validate_capacity_pool_name,
            help = "Name of the capacity pool you want to create",
            value_name = "POOL"
        )]
        name: String,
        #[arg(
            long,
            value_parser = NonEmptyStringValueParser::new(),
            help = "Cluster mode: EC2 instance type backing the pool's cluster"
        )]
        instance_type: Option<String>,
        #[arg(
            long,
            value_parser = value_parser!(u32).range(1..),
            help = "Cluster mode: number of shards in the backing cluster"
        )]
        shard_count: Option<u32>,
        #[arg(
            long,
            value_parser = value_parser!(u32).range(20..=99),
            help = "Cluster mode: percent of each node's memory held back from data (20-99)",
            value_name = "PERCENT"
        )]
        reserved_memory_percent: Option<u32>,
        #[arg(
            long,
            value_parser = parse_bounds,
            help = "Replicas per shard — a single value for cluster-mode pools (e.g. `2`), \
                    a value or range for flex-mode pools (e.g. `1..3`)"
        )]
        replicas_per_shard: Bounds,
        #[arg(
            long,
            value_parser = parse_positive_bounds,
            help = "Flex mode: capacity bounds in GiB — `500` pins, \
                    `100..500` lets Momento auto-scale within the range",
            value_name = "CAPACITY"
        )]
        capacity_gib: Option<Bounds>,
        #[arg(
            long = "family",
            value_parser = NonEmptyStringValueParser::new(),
            help = "Flex mode: capacity family to use \
                    [default is cell-dependent; see `momento pool discover families`]"
        )]
        family: Option<String>,
        #[arg(
            long,
            required = true,
            num_args = 1..,
            value_delimiter = ',',
            value_parser = NonEmptyStringValueParser::new(),
            help = "Availability zone IDs for the backing cluster, e.g. usw2-az1 (comma-delimited) — \
                    ids, not names like us-west-2a",
            value_name = "AVAILABILITY_ZONES"
        )]
        zones: Vec<String>,

        #[arg(
            long = "metrics-iam-role",
            value_parser = NonEmptyStringValueParser::new(),
            help = "Deliver this pool's metrics to your own CloudWatch account using this IAM role. Overrides your account-wide default for just this pool",
            value_name = "IAM_ROLE",
            group = "pool-metrics"
        )]
        metrics_iam_role: Option<String>,
        #[arg(
            long = "metrics-aws-region",
            value_parser = NonEmptyStringValueParser::new(),
            help = "Deliver this pool's metrics to your own CloudWatch account in this AWS region [default: the region this pool runs in]",
            value_name = "REGION",
            requires = "metrics_iam_role",
            conflicts_with_all = ["disable_metrics"]
        )]
        metrics_aws_region: Option<String>,
        #[arg(
            long = "disable-metrics",
            help = "Disable delivery of this pool's metrics to your CloudWatch account. Overrides your account-wide default for just this pool",
            default_value_t = false,
            group = "pool-metrics"
        )]
        disable_metrics: bool,
    },

    #[command(about = "Get your capacity pool's lifecycle status")]
    GetStatus {
        #[arg(
            long,
            short,
            value_parser = validate_capacity_pool_name,
            help = "Name of the capacity pool you want to get the status of",
            value_name = "POOL"
        )]
        name: String,
    },

    #[command(about = "Get the details of your capacity pool")]
    Describe {
        #[arg(
            long,
            short,
            value_parser = validate_capacity_pool_name,
            help = "Name of the capacity pool you want to describe",
            value_name = "POOL"
        )]
        name: String,
    },

    #[command(about = "Update a Momento capacity pool")]
    Update {
        #[arg(
            long,
            short,
            value_parser = validate_capacity_pool_name,
            help = "Name of the capacity pool you want to update",
            value_name = "POOL"
        )]
        name: String,
        #[arg(
            long,
            value_parser = NonEmptyStringValueParser::new(),
            help = "Cluster mode: new EC2 instance type for the backing cluster; omit to leave unchanged",
            value_name = "NEW_INSTANCE_TYPE",
        )]
        instance_type: Option<String>,
        #[arg(
            long,
            value_parser = value_parser!(u32).range(1..),
            help = "Cluster mode: new shard count for the backing cluster; omit to leave unchanged",
            value_name = "NEW_SHARD_COUNT",
        )]
        shard_count: Option<u32>,
        #[arg(
            long,
            value_parser = value_parser!(u32).range(20..=99),
            help = "Cluster mode: new percent of each node's memory held back from data (20-99); \
                    omit to leave unchanged",
            value_name = "NEW_PERCENT",
        )]
        reserved_memory_percent: Option<u32>,
        #[arg(
            long,
            help = "Cluster mode: return to the default reserved memory for the instance type",
            default_value_t = false,
            conflicts_with = "reserved_memory_percent"
        )]
        default_reserved_memory: bool,
        #[arg(
            long,
            value_parser = parse_bounds,
            help = "New replicas per shard — a single value for cluster-mode pools (e.g. `2`), \
                    a value or range for flex-mode pools (e.g. `1..3`); \
                    omit to leave unchanged",
            value_name = "NEW_REPLICAS_PER_SHARD",
        )]
        replicas_per_shard: Option<Bounds>,
        #[arg(
            long,
            value_parser = parse_positive_bounds,
            help = "Flex mode: new capacity bounds in GiB — `500` pins, \
                   `100..500` lets Momento auto-scale within the range; \
                    omit to leave unchanged",
            value_name = "NEW_CAPACITY",
        )]
        capacity_gib: Option<Bounds>,

        #[arg(
            long = "family",
            value_parser = NonEmptyStringValueParser::new(),
            help = "Flex mode: new capacity family; omit to leave unchanged",
        )]
        family_name: Option<String>,
        #[arg(
            long,
            help = "Flex mode: pin to the cell's current default family \
                    [See `momento pool discover families`]",
            default_value_t = false,
            conflicts_with = "family_name"
        )]
        default_family: bool,

        #[arg(
            long,
            num_args = 1..,
            value_delimiter = ',',
            value_parser = NonEmptyStringValueParser::new(),
            help = "Replace the zone set with these AZ IDs, e.g. usw2-az1 (comma-delimited) — \
                    ids, not names like us-west-2a; omit to leave unchanged",
            value_name = "NEW_AVAILABILITY_ZONES",
        )]
        zones: Vec<String>,

        #[arg(
            long = "metrics-iam-role",
            value_parser = NonEmptyStringValueParser::new(),
            help = "Deliver this pool's metrics to your own CloudWatch account using this IAM role. \
                    Overrides your account-wide default for just this pool. Omit to leave unchanged",
            value_name = "IAM_ROLE"
        )]
        metrics_iam_role: Option<String>,
        #[arg(
            long = "metrics-aws-region",
            value_parser = NonEmptyStringValueParser::new(),
            help = "Deliver this pool's metrics to your own CloudWatch account in this AWS region; omit to leave unchanged",
            value_name = "REGION"
        )]
        metrics_aws_region: Option<String>,
        #[arg(
            long = "default-metrics-aws-region",
            help = "Remove this pool's metrics AWS region configuration so they deliver to the region this pool runs in; omit to leave unchanged",
            default_value_t = false,
            conflicts_with = "metrics_aws_region"
        )]
        default_metrics_aws_region: bool,
        #[arg(
            long = "disable-metrics",
            help = "Disable delivery of this pool's metrics to your CloudWatch account. Overrides your account-wide default for just this pool",
            default_value_t = false
        )]
        disable_metrics: bool,
        #[arg(
            long = "remove-metrics-config",
            help = "Remove this pool's metrics configuration so it follows your account-wide default",
            default_value_t = false
        )]
        remove_metrics_config: bool,
    },

    #[command(about = "Delete a Momento capacity pool")]
    Delete {
        #[arg(
            long,
            short,
            value_parser = validate_capacity_pool_name,
            help = "Name of the capacity pool you want to delete",
            value_name = "POOL"
        )]
        name: String,
    },

    #[command(about = "List all your Momento capacity pools")]
    List {},

    #[command(
        about = "List capacity pool configurations & types that are available for your account and cell/endpoint"
    )]
    Discover {
        #[command(subcommand)]
        operation: CapacityPoolDiscoverCommand,
    },
}

#[derive(Debug, Parser, Clone)]
pub enum CapacityPoolDiscoverCommand {
    #[command(about = "List the capacity families available for your flex-mode capacity pools")]
    Families {},

    #[command(about = "List the instance types available for your explicit-mode capacity pools")]
    InstanceTypes {},
}
