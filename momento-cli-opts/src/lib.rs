use std::error::Error;

use clap::CommandFactory;
use clap::Parser;
use clap::{builder::NonEmptyStringValueParser, value_parser};

mod utils;
use chrono::NaiveDate;
use std::time::Duration;
use utils::{
    parse_bounds, parse_date, parse_positive, parse_positive_bounds, parse_to_json,
    validate_capacity_pool_name, MovedCommandArgs,
};
pub use utils::{Bounds, ROLE_PERMISSIONS_SAMPLE};

#[derive(Copy, Clone, Debug, PartialEq, Eq, PartialOrd, Ord, clap::ValueEnum)]
pub enum LoginMode {
    Browser,
    Qr,
}

#[derive(Debug, Parser)]
#[command(
    version,
    bin_name = "momento",
    name = "momento",
    about = "Command line tool for Momento"
)]
pub struct Momento {
    #[arg(name = "verbose", global = true, long, help = "Log more information")]
    pub verbose: bool,

    #[arg(
        long,
        short,
        default_value = "default",
        global = true,
        value_parser = NonEmptyStringValueParser::new(),
        help = "User profile"
    )]
    pub profile: String,

    #[command(subcommand)]
    pub command: Subcommand,
}

impl Momento {
    pub fn meta_command() -> clap::Command {
        Momento::command()
    }
}

#[derive(Debug, Parser)]
pub enum Subcommand {
    #[command(about = "Interact with Momento API keys")]
    ApiKey {
        #[arg(
            long,
            global = true,
            value_parser = NonEmptyStringValueParser::new(),
            help = "An explicit Momento API key that already grants auth-management access on your account [default: your profile's API key]"
        )]
        api_key: Option<String>,

        #[command(subcommand)]
        operation: ApiKeyCommand,
    },
    #[command(about = "Interact with custom roles for API keys")]
    Role {
        #[arg(
            long,
            global = true,
            value_parser = NonEmptyStringValueParser::new(),
            help = "An explicit Momento API key that already grants auth-management access on your account [default: your profile's API key]"
        )]
        api_key: Option<String>,

        #[command(subcommand)]
        operation: CustomRoleCommand,
    },

    #[command(about = "Interact with your Momento Cache capacity pools")]
    Pool {
        #[arg(
            long,
            global = true,
            value_parser = NonEmptyStringValueParser::new(),
            help = "An explicit Momento API key to use [default: your profile's API key]"
        )]
        api_key: Option<String>,

        #[arg(
            long,
            short,
            global = true,
            value_parser = NonEmptyStringValueParser::new(),
            help = "An explicit hostname to use. Example: cell-us-east-1-1.prod.a.momentohq.com"
        )]
        endpoint: Option<String>,

        #[command(subcommand)]
        operation: CapacityPoolCommand,
    },

    #[command(about = "Interact with your Momento Cache databases")]
    Database {
        #[arg(
            long,
            global = true,
            value_parser = NonEmptyStringValueParser::new(),
            help = "An explicit Momento API key to use [default: your profile's API key]"
        )]
        api_key: Option<String>,

        #[arg(
            long,
            short,
            global = true,
            value_parser = NonEmptyStringValueParser::new(),
            help = "An explicit hostname to use. Example: cell-us-east-1-1.prod.a.momentohq.com"
        )]
        endpoint: Option<String>,

        #[command(subcommand)]
        operation: DatabaseCommand,
    },

    #[command(
        about = "**LEGACY** Interact with Serverless Cache.",
        before_help = "
!!                                                                !!
!!                         Legacy feature                         !!
!!   For more information, contact us at support@momentohq.com.   !!
!!                                                                !!

Serverless Cache (`momento cache`) is a legacy Momento product.
Where possible, we recommend using Momento Cache (`momento pool` + `momento database`) instead.
For more information, see https://docs.momentohq.com/product/cache
or reach out at support@momentohq.com.
"
    )]
    Cache {
        #[arg(
            long,
            global = true,
            value_parser = NonEmptyStringValueParser::new(),
            help = "An explicit Momento API key to use [default: your profile's API key]"
        )]
        api_key: Option<String>,

        #[arg(
            long,
            short,
            global = true,
            value_parser = NonEmptyStringValueParser::new(),
            help = "An explicit hostname to use. Example: cell-us-east-1-1.prod.a.momentohq.com"
        )]
        endpoint: Option<String>,

        #[command(subcommand)]
        operation: CacheCommand,
    },
    #[command(
        about = "Interact with topics",
        before_help = "
Momento Topics require a Serverless Cache (legacy), which serves as a namespace
for your topics. If you haven't already, call `cache create`
to make one!

To create a topic, subscribe to it.
To delete a topic, stop subscribing to it."
    )]
    Topic {
        #[arg(
            long,
            global = true,
            value_parser = NonEmptyStringValueParser::new(),
            help = "An explicit Momento API key to use [default: your profile's API key]"
        )]
        api_key: Option<String>,

        #[arg(
            long,
            short,
            global = true,
            value_parser = NonEmptyStringValueParser::new(),
            help = "An explicit hostname to use. Example: cell-us-east-1-1.prod.a.momentohq.com"
        )]
        endpoint: Option<String>,

        #[command(subcommand)]
        operation: TopicCommand,
    },
    #[command(about = "Configure credentials")]
    Configure {
        #[arg(long, short, hide = true)]
        quick: bool,
        #[arg(
            long,
            short,
            help = "Overwrite credentials by providing an api key v2 and endpoint"
        )]
        api_key_and_endpoint: bool,
        #[arg(
            long,
            short,
            help = "Overwrite credentials by providing a disposable auth token or legacy v1 api key"
        )]
        disposable_token: bool,
    },
    #[command(about = "Manage accounts", hide = true)]
    Account {
        #[command(subcommand)]
        operation: AccountCommand,
    },
    #[command(
        about = "**PREVIEW** features which are in beta. Feedback is welcome!",
        hide = true
    )]
    Preview {
        #[command(subcommand)]
        operation: PreviewCommand,
    },
}

const SIGNUP_DEPRECATED_MSG: &str =
    "*DECOMMISSIONED* Please go to the Momento Console (https://console.gomomento.com) to sign up.";

#[derive(Debug, Parser)]
pub enum AccountCommand {
    #[command(about = SIGNUP_DEPRECATED_MSG)]
    Signup {
        // We've kept these subcommands as options so that if someone calls one of them
        // they get a helpful error message to go to the console.
        #[command(subcommand)]
        signup_operation: Option<CloudSignupCommand>,
    },
}

#[derive(Debug, Parser)]
pub enum FunctionCommand {
    #[command(about = "Create or update a Momento Function")]
    PutFunction {
        #[arg(
            long = "cache-name",
            short,
            value_parser = NonEmptyStringValueParser::new(),
            help = "Name of the Serverless Cache (legacy) you want to use as your function namespace [default: your profile's default cache]",
            value_name = "CACHE"
        )]
        cache_name: Option<String>,
        #[arg(
            long = "name",
            short,
            value_parser = NonEmptyStringValueParser::new(),
            help = "Name of the function you want to create or update",
            value_name = "FUNCTION"
        )]
        name: String,
        #[arg(
            long = "wasm-file",
            short,
            value_parser = NonEmptyStringValueParser::new(),
            help = ".wasm file compiled with wasm32-wasip2",
            value_name = "WASM"
        )]
        wasm_file: Option<String>,
        #[arg(
            long = "id-uploaded-wasm",
            short,
            value_parser = NonEmptyStringValueParser::new(),
            help = "ID of a Wasm binary previously uploaded to Momento Functions",
            value_name = "WASM"
        )]
        id_uploaded_wasm: Option<String>,
        #[arg(
            long = "version-uploaded-wasm",
            short,
            help = "Version number of a Wasm binary previously uploaded to Momento Functions",
            value_name = "WASM"
        )]
        version_uploaded_wasm: Option<u32>,
        #[arg(long = "description", short, help = "Description")]
        description: Option<String>,
        #[arg(
            long = "env-var",
            short = 'E',
            value_parser = parse_env::<String, String>,
            help = "Environment variables to provide to your function. Example: -E KEY1=value_1 -E KEY2=value_2",
            value_name = "WASM"
        )]
        environment_variables: Vec<(String, String)>,
        #[arg(
            long = "metrics-iam-role",
            value_parser = NonEmptyStringValueParser::new(),
            help = "Deliver this function's metrics to your own CloudWatch account using this IAM role. Overrides your account-wide default for just this function",
            value_name = "IAM_ROLE",
            group = "function-metrics"
        )]
        metrics_iam_role: Option<String>,
        #[arg(
            long = "disable-metrics",
            help = "Disable delivery of this function's metrics to your CloudWatch account. Overrides your account-wide default for just this function",
            default_value_t = false,
            group = "function-metrics"
        )]
        disable_metrics: bool,
        #[arg(
            long = "remove-metrics-config",
            help = "Remove this function's metrics configuration so it follows your account-wide default",
            default_value_t = false,
            group = "function-metrics"
        )]
        remove_metrics_config: bool,
    },
    #[command(
        about = "Update a Momento Function's configuration",
        group(
            clap::ArgGroup::new("function-specifier")
                .required(true)
                .args(["function_name", "function_id"]),
        ),
        group(
            // Not required: a config update may change only the version, only the metrics
            // configuration, or both. At least one is enforced at runtime.
            clap::ArgGroup::new("version")
                .required(false)
                .args(["pin_version", "use_latest_version"]),
        ),
    )]
    PutFunctionConfig {
        #[arg(
            long = "cache-name",
            short,
            value_parser = NonEmptyStringValueParser::new(),
            help = "Name of the Serverless Cache (legacy) used as your function namespace [default: your profile's default cache]",
            value_name = "CACHE"
        )]
        cache_name: Option<String>,

        #[arg(
            long = "name",
            short = 'n',
            value_parser = NonEmptyStringValueParser::new(),
            help = "Name of the function you want to update",
            value_name = "FUNCTION"
        )]
        function_name: Option<String>,
        #[arg(
            long = "id",
            short = 'i',
            value_parser = NonEmptyStringValueParser::new(),
            help = "ID of the function you want to update",
            value_name = "FUNCTION_ID"
        )]
        function_id: Option<String>,

        #[arg(
            long = "pin-version",
            help = "Always invoke this specific version of the function. Example: --pin-version 42",
            value_name = "VERSION"
        )]
        pin_version: Option<u32>,
        #[arg(
            long = "use-latest-version",
            help = "Always invoke the latest available version of the function",
            default_value_t = false
        )]
        use_latest_version: bool,

        #[arg(
            long = "metrics-iam-role",
            value_parser = NonEmptyStringValueParser::new(),
            help = "Deliver this function's metrics to your own CloudWatch account using this IAM role. Overrides your account-wide default for just this function",
            value_name = "IAM_ROLE",
            group = "function-metrics"
        )]
        metrics_iam_role: Option<String>,
        #[arg(
            long = "disable-metrics",
            help = "Disable delivery of this function's metrics to your CloudWatch account. Overrides your account-wide default for just this function",
            default_value_t = false,
            group = "function-metrics"
        )]
        disable_metrics: bool,
        #[arg(
            long = "remove-metrics-config",
            help = "Remove this function's metrics configuration so it follows your account-wide default",
            default_value_t = false,
            group = "function-metrics"
        )]
        remove_metrics_config: bool,
    },
    #[command(about = "Create or update a Wasm source that can be used in a Momento Function")]
    PutWasm {
        #[arg(
            long = "name",
            short,
            value_parser = NonEmptyStringValueParser::new(),
            help = "Wasm source name"
        )]
        name: String,
        #[arg(
            long = "wasm-file",
            short,
            value_parser = NonEmptyStringValueParser::new(),
            help = ".wasm file compiled with wasm32-wasip2",
            value_name = "WASM"
        )]
        wasm_file: String,
        #[arg(long = "description", short, help = "Description")]
        description: Option<String>,
    },
    #[command(about = "Call a Momento Function")]
    InvokeFunction {
        #[arg(
            long = "cache-name",
            short,
            value_parser = NonEmptyStringValueParser::new(),
            help = "Name of the Serverless Cache (legacy) used as your function namespace [default: your profile's default cache]",
            value_name = "CACHE"
        )]
        cache_name: Option<String>,

        #[arg(
            long = "name",
            short,
            value_parser = NonEmptyStringValueParser::new(),
            help = "Name of the function you want to invoke",
            value_name = "FUNCTION"
        )]
        name: String,

        #[arg(
            long = "data",
            short,
            help = "HTTP payload body to send to your function"
        )]
        data: Option<String>,

        #[arg(
            long = "path",
            help = "Path (and/or query string) to append to your function's endpoint URL. Examples: /my/path or /my/path?someKey=someValue or just ?someKey=someValue"
        )]
        path: Option<String>,

        #[arg(
            long = "method",
            alias = "request",
            short = 'X',
            default_value = "POST",
            value_parser = NonEmptyStringValueParser::new(),
            help = "HTTP request method to invoke your function with"
        )]
        method: String,

        #[arg(
            long = "headers",
            short = 'H',
            help = "HTTP headers to send to your function (as a JSON string)"
        )]
        headers: Option<String>,
    },
    #[command(about = "List all Momento Functions in the given Serverless Cache namespace")]
    ListFunctions {
        #[arg(
            long = "cache-name",
            short,
            value_parser = NonEmptyStringValueParser::new(),
            help = "Name of the Serverless Cache (legacy) you want to check [default: your profile's default cache]",
            value_name = "CACHE"
        )]
        cache_name: Option<String>,
    },
    #[command(about = "List all versions of a Momento Function")]
    ListFunctionVersions {
        #[arg(
            long = "id",
            short,
            value_parser = NonEmptyStringValueParser::new(),
            help = "Function ID"
        )]
        function_id: String,
    },
    #[command(about = "List all Wasm sources")]
    ListWasms {},
}

// For help text over in `momento` validation:
pub const CLUSTER_POOL_CREATE_ARGS_TEXT: &str =
    "--instance-type\n--shard-count\n--replicas-per-shard\n--zones\n(optionally:) --reserved-memory-percent";
pub const CLUSTER_POOL_UPDATE_ARGS_TEXT: &str =
    "--instance-type\n--shard-count\n--replicas-per-shard\n--zones\n--reserved-memory-percent or --default-reserved-memory";
pub const FLEX_POOL_CREATE_ARGS_TEXT: &str =
    "--capacity-gib\n--replicas-per-shard\n--zones\n(optionally:) --family";
pub const FLEX_POOL_UPDATE_ARGS_TEXT: &str =
    "--capacity-gib\n--replicas-per-shard\n--zones\n(optionally:) --family or --default-family";

#[derive(Debug, Parser)]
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
        about = "List pool configurations & types that are available for your account and cell/endpoint"
    )]
    Discover {
        #[command(subcommand)]
        operation: CapacityPoolDiscoverCommand,
    },
}

#[derive(Debug, Parser)]
pub enum CapacityPoolDiscoverCommand {
    #[command(about = "List the flex-mode capacity families available to you")]
    Families {},

    #[command(about = "List the explicit-mode instance types available to you")]
    InstanceTypes {},
}

#[derive(Debug, Parser)]
pub enum DatabaseCommand {
    #[command(about = "Create a Momento database")]
    Create {
        #[arg(
            long,
            short = 'n',
            value_parser = NonEmptyStringValueParser::new(),
            help = "Name of the database you want to create",
            value_name = "DATABASE"
        )]
        name: String,
        #[arg(
            long,
            value_parser = NonEmptyStringValueParser::new(),
            help = "Name of the capacity pool to pin the database to",
            value_name = "POOL"
        )]
        pool_name: String,

        #[arg(
            long = "metrics-iam-role",
            value_parser = NonEmptyStringValueParser::new(),
            help = "Deliver this database's metrics to your own CloudWatch account using this IAM role. Overrides your capacity pool's default for just this database",
            value_name = "IAM_ROLE",
            group = "database-metrics"
        )]
        metrics_iam_role: Option<String>,
        #[arg(
            long = "metrics-aws-region",
            value_parser = NonEmptyStringValueParser::new(),
            help = "Deliver this database's metrics to your own CloudWatch account in this AWS region [default: the region this database runs in]",
            value_name = "REGION",
            requires = "metrics_iam_role",
            conflicts_with_all = ["disable_metrics"]
        )]
        metrics_aws_region: Option<String>,
        #[arg(
            long = "disable-metrics",
            help = "Disable delivery of this database's metrics to your CloudWatch account. Overrides your capacity pool's default for just this database",
            default_value_t = false,
            group = "database-metrics"
        )]
        disable_metrics: bool,
    },
    #[command(about = "Get the details of your Momento database")]
    Describe {
        #[arg(
            long,
            short = 'n',
            value_parser = NonEmptyStringValueParser::new(),
            help = "Name of the database you want to describe",
            value_name = "DATABASE"
        )]
        name: String,
    },
    #[command(about = "Update a Momento database")]
    Update {
        #[arg(
            long,
            short = 'n',
            value_parser = NonEmptyStringValueParser::new(),
            help = "Name of the database you want to update",
            value_name = "DATABASE"
        )]
        name: String,

        #[arg(
            long = "metrics-iam-role",
            value_parser = NonEmptyStringValueParser::new(),
            help = "Deliver this database's metrics to your own CloudWatch account using this IAM role. \
                    Overrides your capacity pool's default for just this database. Omit to leave unchanged",
            value_name = "IAM_ROLE"
        )]
        metrics_iam_role: Option<String>,
        #[arg(
            long = "metrics-aws-region",
            value_parser = NonEmptyStringValueParser::new(),
            help = "Deliver this database's metrics to your own CloudWatch account in this AWS region; omit to leave unchanged",
            value_name = "REGION"
        )]
        metrics_aws_region: Option<String>,
        #[arg(
            long = "default-metrics-aws-region",
            help = "Remove this database's metrics AWS region configuration so they deliver to the region this database runs in; omit to leave unchanged",
            default_value_t = false,
            conflicts_with = "metrics_aws_region"
        )]
        default_metrics_aws_region: bool,
        #[arg(
            long = "disable-metrics",
            help = "Disable delivery of this database's metrics to your CloudWatch account. Overrides your capacity pool's default for just this database",
            default_value_t = false
        )]
        disable_metrics: bool,
        #[arg(
            long = "remove-metrics-config",
            help = "Remove this database's metrics configuration so it follows your capacity pool's default",
            default_value_t = false
        )]
        remove_metrics_config: bool,
    },
    #[command(about = "Delete a Momento database")]
    Delete {
        #[arg(
            long,
            short = 'n',
            value_parser = NonEmptyStringValueParser::new(),
            help = "Name of the database you want to delete",
            value_name = "DATABASE"
        )]
        name: String,
    },
    #[command(about = "List all your Momento databases")]
    List {},
}

#[derive(Debug, Parser)]
pub enum PreviewCommand {
    #[command(
        about = "**PREVIEW** Query your AWS account to find optimizations with Momento",
        before_help = "
!!                                                                !!
!!                        Preview feature                         !!
!!   For more information, contact us at support@momentohq.com.   !!
!!                                                                !!

This command will be used to fetch information about your Elasticache clusters and DynamoDB tables
to help find opportunities for optimizations with Momento.
"
    )]
    CloudLinter {
        #[arg(long, short, help = "The AWS region to examine")]
        region: String,
        #[arg(
            long = "enable-ddb-ttl-check",
            help = "Opt in to check whether ddb tables have ttl enabled. If there are lots of tables, this could slow down data collection"
        )]
        enable_ddb_ttl_check: bool,
        #[arg(
            long = "enable-gsi",
            help = "Opt in to check metrics on dynamodb gsi's. If there are lots of tables with gsi's, this could slow down data collection"
        )]
        enable_gsi: bool,
        #[arg(
            long = "enable-s3",
            help = "Opt in to check metrics on s3. If there are lots of s3 buckets, this could slow down data collection"
        )]
        enable_s3: bool,
        #[arg(
            long = "enable-api-gateway",
            help = "Opt in to check metrics on API Gateway"
        )]
        enable_api_gateway: bool,
        #[arg(
            value_enum,
            long = "resource",
            help = "Pass in a specific resource type to only collect data on that resource. Example: --resource dynamo"
        )]
        resource: Option<CloudLinterResources>,
        #[arg(
            long = "metric-collection-rate",
            help = "tps at which to invoke the aws `get-metric-data` api",
            default_value = "10"
        )]
        metric_collection_rate: u32,
        #[arg(
            long = "start-date",
            value_parser = parse_date,
            help = "The inclusive UTC start date of the metric collection period (YYYY-MM-DD) [default: end date - 30 days]"
        )]
        metric_start_date: Option<NaiveDate>,
        #[arg(
            long = "end-date",
            value_parser = parse_date,
            help = "The inclusive UTC end date of the metric collection period (YYYY-MM-DD) [default: the current date]"
        )]
        metric_end_date: Option<NaiveDate>,
    },
    #[command(
        about = "**PREVIEW** Interact with your Momento Functions",
        before_help = "
Momento Functions require a Serverless Cache (legacy), which serves as a namespace
for your Functions. If you haven't already, call `cache create`
to make one!

For more information about Momento Functions, visit our repo:
https://github.com/momentohq/functions/"
    )]
    Function {
        #[arg(
            long,
            global = true,
            value_parser = NonEmptyStringValueParser::new(),
            help = "An explicit Momento API key to use [default: your profile's API key]"
        )]
        api_key: Option<String>,

        #[arg(
            long,
            short,
            global = true,
            value_parser = NonEmptyStringValueParser::new(),
            help = "An explicit hostname to use. Example: cell-us-east-1-1.prod.a.momentohq.com"
        )]
        endpoint: Option<String>,

        #[command(subcommand)]
        operation: FunctionCommand,
    },

    // Placeholder "commands" while customers learn of the move out of `preview`:
    #[command(
        about = "*RELEASED 🎉* Use `momento pool` without the `preview`",
        hide = true
    )]
    Pool(MovedCommandArgs),
    #[command(
        about = "*RELEASED 🎉* Use `momento database` without the `preview`",
        hide = true
    )]
    Database(MovedCommandArgs),
}

#[derive(Debug, Parser)]
pub enum AuthenticatedApiKeyCommand {
    #[command(
        about = "Generate a Momento API key",
        group(
            clap::ArgGroup::new("role-selector")
                .required(true)
                .args(["role_id", "role_name"]),
        ),
        group(
            clap::ArgGroup::new("expiry")
                .multiple(false)
                .args(["expires_at_epoch_seconds", "expires_in", "expires_on"]),
        ),
    )]
    Create {
        #[arg(
            long,
            short,
            value_parser = NonEmptyStringValueParser::new(),
            help = "What the API key is for, recorded on the key"
        )]
        description: String,

        #[arg(
            long = "role",
            short = 'r',
            value_parser = NonEmptyStringValueParser::new(),
            help = "Role the key carries, by role name ('momento role list --all')",
            value_name = "ROLE",
        )]
        role_name: Option<String>,

        #[arg(
            long,
            value_parser = NonEmptyStringValueParser::new(),
            help = "Role the key carries, by role ID ('momento role list --all')",
            value_name = "ROLE_ID",
        )]
        role_id: Option<String>,

        #[arg(
            long,
            help = "Expiry as unix epoch seconds. \
                    When this, --expires-in, and --expires-on are all unset, \
                    the key never expires"
        )]
        expires_at_epoch_seconds: Option<u64>,

        #[arg(
            long,
            value_parser = humantime::parse_duration,
            help = "Expiry as a duration from now, e.g. 30d or 12h",
        )]
        expires_in: Option<Duration>,

        #[arg(
            long,
            value_parser = parse_date,
            help = "Expiry as a date (YYYY-MM-DD). If set, the key expires at \
                    midnight UTC at the beginning of that date",
        )]
        expires_on: Option<NaiveDate>,

        #[arg(
            long,
            help = "Opt out of creating a refresh token for an expiring key",
            default_value_t = false
        )]
        exclude_refresh_token: bool,
    },

    #[command(about = "Get the details of a Momento API key")]
    Describe {
        #[arg(
            long,
            short,
            value_parser = NonEmptyStringValueParser::new(),
            help = "ID of the API key you want to describe",
            value_name = "API_KEY_ID",
        )]
        id: String,
    },

    #[command(about = "Revoke a Momento API key, disabling it immediately")]
    Revoke {
        #[arg(
            long,
            short,
            value_parser = NonEmptyStringValueParser::new(),
            help = "ID of the API key you want to revoke ('momento api-key list')",
            value_name = "API_KEY_ID",
        )]
        id: String,
    },

    #[command(about = "List your API keys")]
    List {
        #[arg(
            long,
            short,
            value_parser = value_parser!(u32).range(1..101),
            default_value = "100",
            help = "The maximum number of API keys to return in a single page. Must be between 1 and 100, inclusive",
            value_name = "LIMIT_PER_PAGE",
        )]
        limit: Option<u32>,
    },
}

#[derive(Debug, Parser)]
pub enum ApiKeyCommand {
    #[command(flatten)]
    AuthenticatedSubcommand(AuthenticatedApiKeyCommand),

    #[command(about = "Parse embedded data from a Momento API key or disposable token")]
    Decode {
        #[arg(
            value_parser = NonEmptyStringValueParser::new(),
            help = "The Momento API key or token that you want to parse. \
                    This can be a console/SDK envelope or a bare JWT"
        )]
        api_key: String,
    },

    #[command(about = "Refresh a Momento API key")]
    Refresh {
        #[arg(
            long,
            short = 't',
            value_parser = NonEmptyStringValueParser::new(),
            help = "The refresh token returned from when the key was generated or last refreshed",
            value_name = "REFRESH_TOKEN",
        )]
        refresh_token: String,

        #[arg(
            long,
            help = "Shortened expiry as unix epoch seconds. \
                    When this, --expires-in, and --expires-on are all unset, \
                    calculates the same lifetime as the original key"
        )]
        expires_at_epoch_seconds: Option<u64>,

        #[arg(
            long,
            value_parser = humantime::parse_duration,
            help = "Shortened expiry as a duration from now, e.g. 30d or 12h",
        )]
        expires_in: Option<Duration>,

        #[arg(
            long,
            value_parser = parse_date,
            help = "Shortened expiry as a date (YYYY-MM-DD). If set, the key expires at \
                    midnight UTC at the beginning of that date",
        )]
        expires_on: Option<NaiveDate>,
    },
}

#[derive(Debug, Parser)]
pub enum CustomRoleCommand {
    #[command(about = "Create a custom role for your Momento API keys")]
    Create {
        #[arg(
            long,
            short,
            value_parser = NonEmptyStringValueParser::new(),
            help = "Name of the role you want to create",
            value_name = "CUSTOM_ROLE"
        )]
        name: String,

        #[arg(long, short, help = "Description for your custom role")]
        description: Option<String>,

        #[arg(
            long,
            value_parser = parse_to_json,
            help = format!(
                "The grant as JSON, or '@path' to a file holding it.\n\
                 Sample: {ROLE_PERMISSIONS_SAMPLE}\n\
                 More at https://docs.momentohq.com/platform/authentication/roles-http-api#full-permission-set-example"
            ),
            value_name = "PERMISSIONS",
        )]
        permission_set: String,
    },

    #[command(
        about = "Get the details of a role that's available for your Momento API keys",
        group(
            clap::ArgGroup::new("role-selector")
                .required(true)
                .args(["id", "name"]),
        ),
    )]
    Describe {
        #[arg(
            long,
            short,
            value_parser = NonEmptyStringValueParser::new(),
            help = "Name of the role you want to describe",
            value_name = "ROLE",
        )]
        name: Option<String>,

        #[arg(
            long,
            short,
            value_parser = NonEmptyStringValueParser::new(),
            help = "ID of the role you want to describe",
            value_name = "ROLE_ID",
        )]
        id: Option<String>,
    },

    #[command(
        about = "Update a custom role that's available for your Momento API keys",
        group(
            clap::ArgGroup::new("role-selector")
                .required(true)
                .args(["id", "name"]),
        ),
        group(
            clap::ArgGroup::new("update-field")
                .required(true)
                .multiple(true)
                .args(["new_name", "description", "permission_set"]),
        ),
    )]
    Update {
        #[arg(
            long,
            short,
            value_parser = NonEmptyStringValueParser::new(),
            help = "Name of the role you want to update",
            value_name = "CUSTOM_ROLE",
        )]
        name: Option<String>,

        #[arg(
            long,
            short,
            value_parser = NonEmptyStringValueParser::new(),
            help = "ID of the role you want to update",
            value_name = "CUSTOM_ROLE_ID",
        )]
        id: Option<String>,

        #[arg(
            long = "rename",
            value_parser = NonEmptyStringValueParser::new(),
            help = "New name for your custom role; \
                    omit to leave unchanged",
            value_name = "NEW_NAME"
        )]
        new_name: Option<String>,

        #[arg(
            long,
            short,
            // Empty is allowed! Must be able to *remove* a description
            help = "New description for your custom role; \
                    omit to leave unchanged",
            value_name = "NEW_DESCRIPTION"
        )]
        description: Option<String>,

        #[arg(
            long,
            value_parser = parse_to_json,
            help = format!(
                "The grant as JSON, or '@path' to a file holding it.\n\
                 Completely replaces the old grant; omit to leave unchanged.\n\
                 Sample: {ROLE_PERMISSIONS_SAMPLE}\n\
                 More at https://docs.momentohq.com/platform/authentication/roles-http-api#full-permission-set-example"
            ),
            value_name = "NEW_PERMISSIONS",
        )]
        permission_set: Option<String>,
    },

    #[command(
        about = "Delete a custom role from your Momento API keys",
        group(
            clap::ArgGroup::new("role-selector")
                .required(true)
                .args(["id", "name"]),
        ),
    )]
    #[command(about = "Delete a custom role from your Momento API keys")]
    Delete {
        #[arg(
            long,
            short,
            value_parser = NonEmptyStringValueParser::new(),
            help = "Name of the role you want to delete",
            value_name = "CUSTOM_ROLE",
        )]
        name: Option<String>,

        #[arg(
            long,
            short,
            value_parser = NonEmptyStringValueParser::new(),
            help = "ID of the role you want to delete",
            value_name = "CUSTOM_ROLE_ID",
        )]
        id: Option<String>,
    },

    #[command(about = "List all custom roles that are available for your Momento API keys")]
    List {
        #[arg(
            long,
            short,
            value_parser = value_parser!(u32).range(1..101),
            default_value = "100",
            help = "The maximum number of roles to return in a single page. Must be between 1 and 100, inclusive",
            value_name = "LIMIT_PER_PAGE",
        )]
        limit: Option<u32>,

        #[arg(
            long,
            short,
            help = "List all your available Momento roles, not just your own custom roles",
            default_value_t = false
        )]
        all: bool,
    },
}

#[derive(clap::ValueEnum, PartialEq, Eq, Debug, Clone, Copy)]
pub enum CloudLinterResources {
    ApiGateway,
    S3,
    Dynamo,
    ElastiCache,
    ElastiCacheRedis,
    ElastiCacheMemcached,
    ElastiCacheServerless,
    ElastiCacheValkey,
}

#[derive(Debug, Parser)]
pub enum CloudSignupCommand {
    #[command(about = SIGNUP_DEPRECATED_MSG)]
    Gcp {
        #[arg(long, short)]
        email: Option<String>,
        #[arg(long, short)]
        region: Option<String>,
    },
    #[command(about = SIGNUP_DEPRECATED_MSG)]
    Aws {
        #[arg(long, short)]
        email: Option<String>,
        #[arg(long, short)]
        region: Option<String>,
    },
}

#[derive(Debug, Parser)]
pub enum CacheCommand {
    #[command(
        about = "Create a Serverless Cache (legacy)",
        group(
            clap::ArgGroup::new("cache-name")
                .required(true)
                .args([
                    "cache_name",
                    "cache_name_flag",
                    "cache_name_flag_for_backward_compatibility",
                ]),
        ),
    )]
    Create {
        #[arg(
            value_parser = NonEmptyStringValueParser::new(),
            help = "Name of the cache you want to create. Must be at least 3 characters and unique within your account.",
            value_name = "CACHE"
        )]
        cache_name: Option<String>,

        #[arg(
            long = "cache",
            value_parser = NonEmptyStringValueParser::new(),
            value_name = "CACHE"
        )]
        cache_name_flag: Option<String>,
        #[arg(
            long = "name",
            value_parser = NonEmptyStringValueParser::new(),
            value_name = "CACHE"
        )]
        cache_name_flag_for_backward_compatibility: Option<String>,
    },

    #[command(
        about = "Set your default Serverless Cache (legacy)",
        group(
            clap::ArgGroup::new("cache-name")
                .required(true)
                .args(["cache_name", "cache_name_flag"]),
        ),
    )]
    SetDefault {
        #[arg(
            value_parser = NonEmptyStringValueParser::new(),
            help = "Name to set as your default cache",
            value_name = "CACHE"
        )]
        cache_name: Option<String>,

        #[arg(
            long = "cache",
            value_parser = NonEmptyStringValueParser::new(),
            value_name = "CACHE"
        )]
        cache_name_flag: Option<String>,

        #[arg(
            long = "ttl",
            required = true,
            value_parser = parse_positive,
            help = "Default max time that items will be stored in your caches (in seconds)"
        )]
        ttl_seconds: u64,
    },

    #[command(
        about = "Delete a Serverless Cache (legacy)",
        group(
            clap::ArgGroup::new("cache-name")
                .required(true)
                .args([
                    "cache_name",
                    "cache_name_flag",
                    "cache_name_flag_for_backward_compatibility",
                ]),
        ),
    )]
    Delete {
        #[arg(
            value_parser = NonEmptyStringValueParser::new(),
            help = "Name of the cache you want to delete",
            value_name = "CACHE"
        )]
        cache_name: Option<String>,

        #[arg(
            long = "cache",
            value_parser = NonEmptyStringValueParser::new(),
            value_name = "CACHE"
        )]
        cache_name_flag: Option<String>,
        #[arg(
            long = "name",
            value_parser = NonEmptyStringValueParser::new(),
            value_name = "CACHE"
        )]
        cache_name_flag_for_backward_compatibility: Option<String>,
    },

    #[command(about = "List all your Serverless Caches (legacy)")]
    List {},

    #[command(
        about = "Flush all contents from a Serverless Cache (legacy)",
        group(
            clap::ArgGroup::new("cache-name")
                .required(true)
                .args(["cache_name", "cache_name_flag"])
        ),
    )]
    Flush {
        #[arg(
            value_parser = NonEmptyStringValueParser::new(),
            help = "Name of the cache you want to flush",
            value_name = "CACHE"
        )]
        cache_name: Option<String>,

        #[arg(
            long = "cache",
            value_parser = NonEmptyStringValueParser::new(),
            value_name = "CACHE"
        )]
        cache_name_flag: Option<String>,
    },

    #[command(
        about = "Store an item in a Serverless Cache (legacy)",
        group(
            clap::ArgGroup::new("cache-key")
                .required(true)
                .args(["key", "key_flag"]),
        ),
        group(
            clap::ArgGroup::new("cache-value")
                .required(true)
                .args(["value", "value_flag"]),
        ),
        group(
            clap::ArgGroup::new("cache-name")
                .args(["cache_name", "cache_name_flag_for_backward_compatibility"]),
        ),
    )]
    Set {
        #[arg(
            long = "cache",
            value_parser = NonEmptyStringValueParser::new(),
            help = "Name of the cache you want to use [default: your profile's default cache]",
            value_name = "CACHE"
        )]
        cache_name: Option<String>,
        #[arg(
            long = "name",
            value_parser = NonEmptyStringValueParser::new(),
            value_name = "CACHE"
        )]
        cache_name_flag_for_backward_compatibility: Option<String>,

        // TODO: Add support for non-string key-value
        #[arg(help = "Cache key under which to store the value")]
        key: Option<String>,
        #[arg(long = "key", value_name = "KEY")]
        key_flag: Option<String>,

        #[arg(help = "Cache value to store under the key. This will be stored as UTF-8 bytes.")]
        value: Option<String>,
        #[arg(long = "value", value_name = "VALUE")]
        value_flag: Option<String>,

        #[arg(
            long = "ttl",
            help = "Max time that the item will be stored in cache (in seconds) [default: your profile's default TTL]"
        )]
        ttl_seconds: Option<u64>,
    },

    #[command(
        about = "Get an item from a Serverless Cache (legacy)",
        group(
            clap::ArgGroup::new("cache-key")
                .required(true)
                .args(["key", "key_flag"]),
        ),
        group(
            clap::ArgGroup::new("cache-name")
                .args(["cache_name", "cache_name_flag_for_backward_compatibility"]),
        ),
    )]
    Get {
        #[arg(
            long = "cache",
            value_parser = NonEmptyStringValueParser::new(),
            help = "Name of the cache you want to use [default: your profile's default cache]",
            value_name = "CACHE"
        )]
        cache_name: Option<String>,
        #[arg(
            long = "name",
            value_parser = NonEmptyStringValueParser::new(),
            value_name = "CACHE"
        )]
        cache_name_flag_for_backward_compatibility: Option<String>,

        // TODO: Add support for non-string key-value
        #[arg(help = "Cache key under which to store the value")]
        key: Option<String>,
        #[arg(long = "key", value_name = "KEY")]
        key_flag: Option<String>,
    },

    #[command(
        about = "Delete an item from a Serverless Cache (legacy)",
        group(
            clap::ArgGroup::new("cache-key")
                .required(true)
                .args(["key", "key_flag"]),
        ),
        group(
            clap::ArgGroup::new("cache-name")
                .args(["cache_name", "cache_name_flag_for_backward_compatibility"]),
        ),
    )]
    DeleteItem {
        #[arg(
            long = "cache",
            value_parser = NonEmptyStringValueParser::new(),
            help = "Name of the cache you want to delete from [default: your profile's default cache]",
            value_name = "CACHE"
        )]
        cache_name: Option<String>,
        #[arg(
            long = "name",
            value_parser = NonEmptyStringValueParser::new(),
            value_name = "CACHE"
        )]
        cache_name_flag_for_backward_compatibility: Option<String>,

        // TODO: Add support for non-string key-value
        #[arg(help = "Cache key to delete")]
        key: Option<String>,
        #[arg(long = "key", value_name = "KEY")]
        key_flag: Option<String>,
    },
}

#[derive(Debug, Parser)]
pub enum TopicCommand {
    /// Publish a value to all subscribers of a topic.
    #[command()]
    Publish {
        #[arg(
            long = "cache",
            value_parser = NonEmptyStringValueParser::new(),
            help = "Name of the Serverless Cache (legacy) you want to use as your topic namespace [default: your profile's default cache]",
            value_name = "CACHE"
        )]
        cache_name: Option<String>,

        #[arg(help = "Name of the topic you want to publish to")]
        topic: String,
        #[arg(help = "String message value to publish")]
        value: String,
    },

    /// Subscribe to messages coming in on a topic.
    #[command()]
    Subscribe {
        #[arg(
            long = "cache",
            value_parser = NonEmptyStringValueParser::new(),
            help = "Name of the Serverless Cache (legacy) you want to use as your topic namespace [default: your profile's default cache]",
            value_name = "CACHE"
        )]
        cache_name: Option<String>,

        #[arg(help = "Name of the topic you want to subscribe to")]
        topic: String,
    },
}

fn parse_env<K, V>(s: &str) -> Result<(K, V), Box<dyn Error + Send + Sync + 'static>>
where
    K: std::str::FromStr,
    K::Err: Error + Send + Sync + 'static,
    V: std::str::FromStr,
    V::Err: Error + Send + Sync + 'static,
{
    let equals = s
        .find('=')
        .ok_or_else(|| format!("invalid environment variable syntax: no `=` found in `{s}`"))?;
    let key = s[..equals].parse()?;
    let value = s[equals + 1..].parse()?;
    Ok((key, value))
}
