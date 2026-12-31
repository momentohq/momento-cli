use clap::builder::NonEmptyStringValueParser;
use clap::Parser;

use crate::utils::parse_positive;

// For help text over in `momento` validation:
pub const S3_PERSISTENCE_CREATE_ARGS_TEXT: &str =
    "--s3-bucket\n--s3-region\n(optionally:) --s3-prefix\n(optionally:) --s3-role-arn";
pub const S3_PERSISTENCE_UPDATE_ARGS_TEXT: &str =
    "--s3-bucket\n--s3-region\n--s3-prefix or --remove-s3-prefix\n--s3-role-arn or --remove-s3-role-arn";

#[derive(Debug, Parser, Clone)]
pub enum ObjectStoreCommand {
    #[command(about = "Create a Momento object store")]
    Create {
        #[arg(
            long,
            short,
            value_parser = NonEmptyStringValueParser::new(),
            help = "Name of the object store you want to create",
            value_name = "OBJECT_STORE"
        )]
        name: String,

        #[arg(
            long,
            value_parser = NonEmptyStringValueParser::new(),
            help = "Name of the object store pool to pin the object store to",
            value_name = "POOL"
        )]
        pool_name: String,

        #[arg(
            long,
            required = true,
            value_parser = parse_positive,
            help = "How long objects stay cached in the pool's memory (in milliseconds). \
                    With S3 persistence, reads after the TTL are served from the bucket; \
                    without persistence, they're gone after the TTL, or sooner if the pool runs out of memory",
            value_name = "CACHE_TTL_MILLISECONDS"
        )]
        cache_ttl_millis: u64,

        #[arg(
            long,
            value_parser = NonEmptyStringValueParser::new(),
            help = "S3 bucket to persist objects to",
            value_name = "BUCKET"
        )]
        s3_bucket: Option<String>,
        #[arg(
            long,
            value_parser = NonEmptyStringValueParser::new(),
            help = "AWS region of the S3 bucket",
            value_name = "REGION"
        )]
        s3_region: Option<String>,
        #[arg(
            long,
            value_parser = NonEmptyStringValueParser::new(),
            help = "Key prefix within the S3 bucket for this object store's objects, \
                    e.g. `my-store` (Objects are stored as `<prefix>/<key>`); \
                    omit to use the bucket root",
            value_name = "PREFIX"
        )]
        s3_prefix: Option<String>,
        #[arg(
            long,
            value_parser = NonEmptyStringValueParser::new(),
            help = "IAM role Momento assumes to access your S3 bucket",
            value_name = "IAM_ROLE"
        )]
        s3_role_arn: Option<String>,

        #[arg(
            long,
            help = "Keep objects only in the pool's memory; they're lost \
                    once their cache TTL passes, or sooner if the pool runs out of memory",
            default_value_t = false
        )]
        disable_persistence: bool,
    },

    #[command(about = "Get the details of a Momento object store")]
    Describe {
        #[arg(
            long,
            short,
            value_parser = NonEmptyStringValueParser::new(),
            help = "Name of the object store you want to describe",
            value_name = "OBJECT_STORE",
        )]
        name: String,
    },

    #[command(
        about = "Update a Momento object store",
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
            value_parser = NonEmptyStringValueParser::new(),
            help = "Name of the object store you want to update",
            value_name = "OBJECT_STORE",
        )]
        name: String,

        #[arg(
            long,
            value_parser = parse_positive,
            help = "New cache TTL in milliseconds; omit to leave unchanged",
            value_name = "CACHE_TTL_MILLISECONDS",
            group = "update-field"
        )]
        cache_ttl_millis: Option<u64>,

        #[arg(
            long,
            value_parser = NonEmptyStringValueParser::new(),
            help = "New S3 bucket to persist objects to; omit to leave unchanged",
            value_name = "BUCKET",
            group = "update-field"
        )]
        s3_bucket: Option<String>,
        #[arg(
            long,
            value_parser = NonEmptyStringValueParser::new(),
            help = "New AWS region of the S3 bucket; omit to leave unchanged",
            value_name = "REGION",
            group = "update-field"
        )]
        s3_region: Option<String>,

        #[arg(
            long,
            value_parser = NonEmptyStringValueParser::new(),
            help = "New key prefix within the S3 bucket, e.g. `my-store` \
                   (Objects are stored as `<prefix>/<key>`); omit to leave unchanged",
            value_name = "PREFIX",
            group = "update-field"
        )]
        s3_prefix: Option<String>,
        #[arg(
            long,
            help = "Stop using a key prefix; objects go at the S3 bucket root",
            default_value_t = false,
            conflicts_with = "s3_prefix",
            group = "update-field"
        )]
        remove_s3_prefix: bool,

        #[arg(
            long,
            value_parser = NonEmptyStringValueParser::new(),
            help = "New IAM role Momento assumes to access your S3 bucket; \
                   omit to leave unchanged",
            value_name = "IAM_ROLE",
            group = "update-field"
        )]
        s3_role_arn: Option<String>,
        #[arg(
            long,
            help = "Stop assuming an IAM role for S3 persistence",
            default_value_t = false,
            conflicts_with = "s3_role_arn",
            group = "update-field"
        )]
        remove_s3_role_arn: bool,

        #[arg(
            long,
            help = "Stop persisting to S3; objects live only in the pool's memory",
            default_value_t = false,
            group = "update-field"
        )]
        disable_persistence: bool,
    },

    #[command(about = "Delete a Momento object store")]
    Delete {
        #[arg(
            long,
            short,
            value_parser = NonEmptyStringValueParser::new(),
            help = "Name of the object store you want to delete",
            value_name = "OBJECT_STORE",
        )]
        name: String,
    },

    #[command(about = "List all your Momento object stores")]
    List {},
}
