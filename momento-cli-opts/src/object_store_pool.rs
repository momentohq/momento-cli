use clap::Parser;
use clap::{builder::NonEmptyStringValueParser, value_parser};

use crate::utils::{parse_bounds, parse_positive_bounds, Bounds};

// For help text over in `momento` validation:
pub const CLUSTER_POOL_CREATE_ARGS_TEXT: &str =
    "--instance-type\n--shard-count\n--replicas-per-shard\n--zones";
pub const CLUSTER_POOL_UPDATE_ARGS_TEXT: &str =
    "--instance-type\n--shard-count\n--replicas-per-shard\n--zones";
pub const FLEX_POOL_CREATE_ARGS_TEXT: &str =
    "--capacity-gib\n--replicas-per-shard\n--zones\n(optionally:) --family";
pub const FLEX_POOL_UPDATE_ARGS_TEXT: &str =
    "--capacity-gib\n--replicas-per-shard\n--zones\n(optionally:) --family or --default-family";

pub fn validate_object_store_pool_name(s: &str) -> Result<String, String> {
    if s.is_empty() {
        return Err("pool name cannot be empty".to_string());
    }
    // Note 2026-12-09: /metrics is not yet implemented, but still reserve it here for the future:
    let api_paths = ["families", "instance_types", "metrics"];
    if api_paths.contains(&s) {
        // Gives a nicer error for e.g.:
        // `pool describe -n families` (GET /object_store_pool/families lists the available flex-mode families)
        // `pool create -n families` (405 Method Not Allowed)
        return Err(format!(
            "\"{s}\" is a reserved keyword and cannot be used as an object store pool name"
        ));
    }
    Ok(s.to_string())
}

#[derive(Debug, Parser, Clone)]
pub enum ObjectStorePoolCommand {
    #[command(about = "Create a Momento object store pool")]
    Create {
        #[arg(
            long,
            short,
            value_parser = validate_object_store_pool_name,
            help = "Name of the object store pool you want to create",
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
                    [default is cell-dependent; see `momento object-store-pool discover families`]"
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
    },

    #[command(about = "Get your object store pool's lifecycle status")]
    GetStatus {
        #[arg(
            long,
            short,
            value_parser = validate_object_store_pool_name,
            help = "Name of the object store pool you want to get the status of",
            value_name = "POOL"
        )]
        name: String,
    },

    #[command(about = "Get the details of a Momento object store pool")]
    Describe {
        #[arg(
            long,
            short,
            value_parser = validate_object_store_pool_name,
            help = "Name of the object store pool you want to describe",
            value_name = "POOL",
        )]
        name: String,
    },

    #[command(
        about = "Update a Momento object store pool",
        group(
            clap::ArgGroup::new("update-field")
                .required(true)
                .multiple(true)
        ),
    )]
    Update {
        #[arg(
            long,
            short,
            value_parser = validate_object_store_pool_name,
            help = "Name of the object store pool you want to update",
            value_name = "POOL",
        )]
        name: String,

        #[arg(
            long,
            value_parser = NonEmptyStringValueParser::new(),
            help = "Cluster mode: new EC2 instance type for the backing cluster; omit to leave unchanged",
            value_name = "NEW_INSTANCE_TYPE",
            group = "update-field",
        )]
        instance_type: Option<String>,
        #[arg(
            long,
            value_parser = value_parser!(u32).range(1..),
            help = "Cluster mode: new shard count for the backing cluster; omit to leave unchanged",
            value_name = "NEW_SHARD_COUNT",
            group = "update-field",
        )]
        shard_count: Option<u32>,
        #[arg(
            long,
            value_parser = parse_bounds,
            help = "New replicas per shard — a single value for cluster-mode pools (e.g. `2`), \
                    a value or range for flex-mode pools (e.g. `1..3`); \
                    omit to leave unchanged",
            value_name = "NEW_REPLICAS_PER_SHARD",
            group = "update-field",
        )]
        replicas_per_shard: Option<Bounds>,
        #[arg(
            long,
            value_parser = parse_positive_bounds,
            help = "Flex mode: new capacity bounds in GiB — `500` pins, \
                   `100..500` lets Momento auto-scale within the range; \
                    omit to leave unchanged",
            value_name = "NEW_CAPACITY",
            group = "update-field",
        )]
        capacity_gib: Option<Bounds>,

        #[arg(
            long = "family",
            value_parser = NonEmptyStringValueParser::new(),
            help = "Flex mode: new capacity family; omit to leave unchanged",
            group = "update-field",
        )]
        family_name: Option<String>,
        #[arg(
            long,
            help = "Flex mode: pin to the cell's current default family \
                    [see `momento object-store-pool discover families`]",
            default_value_t = false,
            conflicts_with = "family_name",
            group = "update-field"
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
            group = "update-field",
        )]
        zones: Vec<String>,
    },

    #[command(about = "Delete a Momento object store pool")]
    Delete {
        #[arg(
            long,
            short,
            value_parser = validate_object_store_pool_name,
            help = "Name of the object store pool you want to delete",
            value_name = "POOL",
        )]
        name: String,
    },

    #[command(about = "List all your Momento object store pools")]
    List {},

    #[command(
        about = "List object store pool configurations & types that are available for your account and cell/endpoint"
    )]
    Discover {
        #[command(subcommand)]
        operation: ObjectStorePoolDiscoverCommand,
    },
}

#[derive(Debug, Parser, Clone)]
pub enum ObjectStorePoolDiscoverCommand {
    #[command(about = "List the families available for your flex-mode object store pools")]
    Families {},

    #[command(
        about = "List the instance types available for your explicit-mode object store pools"
    )]
    InstanceTypes {},
}
