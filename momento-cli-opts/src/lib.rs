use clap::builder::NonEmptyStringValueParser;
use clap::CommandFactory;
use clap::Parser;

mod account;
mod api_key;
mod cache;
pub mod capacity_pool;
mod custom_role;
mod database;
mod function;
pub mod object;
pub mod object_store;
pub mod object_store_pool;
mod topic;
pub use account::AccountCommand;
pub use api_key::{ApiKeyCommand, AuthenticatedApiKeyCommand};
pub use cache::CacheCommand;
pub use capacity_pool::{CapacityPoolCommand, CapacityPoolDiscoverCommand};
pub use custom_role::CustomRoleCommand;
pub use database::DatabaseCommand;
pub use function::FunctionCommand;
pub use object::ObjectCommand;
pub use object_store::ObjectStoreCommand;
pub use object_store_pool::{ObjectStorePoolCommand, ObjectStorePoolDiscoverCommand};
pub use topic::TopicCommand;

pub mod utils;
use chrono::NaiveDate;
use utils::parse_date;

pub use custom_role::ROLE_PERMISSIONS_SAMPLE;
pub use utils::Bounds;

#[derive(Copy, Clone, Debug, PartialEq, Eq, PartialOrd, Ord, clap::ValueEnum)]
pub enum LoginMode {
    Browser,
    Qr,
}

#[derive(Debug, Parser, Clone)]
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

#[derive(Debug, Parser, Clone)]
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

    #[command(about = "Interact with your Momento object store pools")]
    ObjectStorePool {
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
        operation: ObjectStorePoolCommand,
    },

    #[command(about = "Interact with your Momento object stores")]
    ObjectStore {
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
        operation: ObjectStoreCommand,
    },

    #[command(about = "Interact with the objects in your Momento object stores")]
    Object {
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
        operation: ObjectCommand,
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

#[derive(Debug, Parser, Clone)]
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

/// Accepts and ignores any arguments, so that a moved command parses successfully
/// and can tell the user where it went instead of failing with a parse error.
#[derive(Debug, clap::Args, Clone)]
pub struct MovedCommandArgs {
    #[arg(trailing_var_arg = true, allow_hyphen_values = true, hide = true)]
    _ignored: Vec<String>,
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
