use std::path::PathBuf;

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
                    without persistence, they're gone",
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
                    once their cache TTL expires or they're evicted",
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

    #[command(
        about = "Store an object in a Momento object store",
        group(
            clap::ArgGroup::new("object-value")
                .required(true)
                .args(["value", "file"]),
        ),
    )]
    PutObject {
        #[arg(
            long,
            short,
            value_parser = NonEmptyStringValueParser::new(),
            help = "Name of the object store to put the object in",
            value_name = "OBJECT_STORE"
        )]
        name: String,

        #[arg(
            long,
            short,
            value_parser = NonEmptyStringValueParser::new(),
            help = "Key to store the object under",
            value_name = "KEY"
        )]
        key: String,

        #[arg(
            long,
            help = "Object contents, stored as UTF-8 bytes",
            value_name = "VALUE"
        )]
        value: Option<String>,
        #[arg(
            long,
            help = "File to read the object's contents from; `-` reads from stdin",
            value_name = "PATH"
        )]
        file: Option<PathBuf>,

        #[arg(
            long,
            value_parser = parse_positive,
            help = "How long until the object expires (in seconds); \
                    omit for no object-level expiry",
            value_name = "TTL_SECONDS"
        )]
        ttl_seconds: Option<u64>,

        #[arg(
            long,
            help = "Keep the object only in the pool's memory, never in the object store's \
                    persistence; it's gone once the object store's cache TTL passes",
            default_value_t = false
        )]
        ephemeral: bool,

        #[arg(
            long,
            value_parser = NonEmptyStringValueParser::new(),
            help = "Content type to store with the object, returned when it's read, \
                    e.g. `application/json`",
            value_name = "CONTENT_TYPE"
        )]
        content_type: Option<String>,

        #[arg(
            long = "metadata",
            value_parser = parse_key_value,
            help = "Metadata to store with the object, returned as a header when it's read; \
                    repeat for multiple entries",
            value_name = "KEY=VALUE"
        )]
        metadata: Vec<(String, String)>,

        #[arg(
            long = "tag",
            value_parser = parse_key_value,
            help = "Tag to attach to the object; repeat for multiple tags",
            value_name = "KEY=VALUE"
        )]
        tags: Vec<(String, String)>,
    },

    #[command(about = "Get an object from a Momento object store")]
    GetObject {
        #[arg(
            long,
            short,
            value_parser = NonEmptyStringValueParser::new(),
            help = "Name of the object store to get the object from",
            value_name = "OBJECT_STORE"
        )]
        name: String,

        #[arg(
            long,
            short,
            value_parser = NonEmptyStringValueParser::new(),
            help = "Key of the object to get",
            value_name = "KEY"
        )]
        key: String,

        #[arg(
            long,
            short,
            help = "File to write the object's contents to [default: stdout]",
            value_name = "PATH"
        )]
        output: Option<PathBuf>,

        #[arg(
            long,
            help = "Use a consistent read instead of the default balanced read",
            default_value_t = false
        )]
        consistent_read: bool,
    },

    #[command(about = "Delete an object from a Momento object store")]
    DeleteObject {
        #[arg(
            long,
            short,
            value_parser = NonEmptyStringValueParser::new(),
            help = "Name of the object store to delete the object from",
            value_name = "OBJECT_STORE"
        )]
        name: String,

        #[arg(
            long,
            short,
            value_parser = NonEmptyStringValueParser::new(),
            help = "Key of the object to delete",
            value_name = "KEY"
        )]
        key: String,
    },
}

fn parse_key_value(s: &str) -> Result<(String, String), String> {
    match s.split_once('=') {
        Some((key, value)) if !key.is_empty() => Ok((key.to_string(), value.to_string())),
        _ => Err(format!("'{s}' is not in the form KEY=VALUE")),
    }
}
