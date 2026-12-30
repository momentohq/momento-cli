use chrono::NaiveDate;

use crate::utils::parse_date;

#[derive(Debug, clap::Args, Clone)]
pub struct CloudLinterArgs {
    #[arg(long, short, help = "The AWS region to examine")]
    pub region: String,
    #[arg(
        long = "enable-ddb-ttl-check",
        help = "Opt in to check whether ddb tables have ttl enabled. If there are lots of tables, this could slow down data collection"
    )]
    pub enable_ddb_ttl_check: bool,

    #[arg(
        long = "enable-gsi",
        help = "Opt in to check metrics on dynamodb gsi's. If there are lots of tables with gsi's, this could slow down data collection"
    )]
    pub enable_gsi: bool,

    #[arg(
        long = "enable-s3",
        help = "Opt in to check metrics on s3. If there are lots of s3 buckets, this could slow down data collection"
    )]
    pub enable_s3: bool,

    #[arg(
        long = "enable-api-gateway",
        help = "Opt in to check metrics on API Gateway"
    )]
    pub enable_api_gateway: bool,

    #[arg(
        value_enum,
        long = "resource",
        help = "Pass in a specific resource type to only collect data on that resource. Example: --resource dynamo"
    )]
    pub resource: Option<CloudLinterResources>,

    #[arg(
        long = "metric-collection-rate",
        help = "tps at which to invoke the aws `get-metric-data` api",
        default_value = "10"
    )]
    pub metric_collection_rate: u32,

    #[arg(
        long = "start-date",
        value_parser = parse_date,
        help = "The inclusive UTC start date of the metric collection period (YYYY-MM-DD) [default: end date - 30 days]"
    )]
    pub metric_start_date: Option<NaiveDate>,

    #[arg(
        long = "end-date",
        value_parser = parse_date,
        help = "The inclusive UTC end date of the metric collection period (YYYY-MM-DD) [default: the current date]"
    )]
    pub metric_end_date: Option<NaiveDate>,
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
