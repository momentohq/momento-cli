use std::path::PathBuf;

use clap::builder::NonEmptyStringValueParser;
use clap::Parser;

use crate::utils::{parse_nonempty_key_value, parse_positive};

#[derive(Debug, Parser, Clone)]
pub enum ObjectCommand {
    #[command(
        about = "Store an object in a Momento object store",
        group(
            clap::ArgGroup::new("object-key")
                .required(true)
                .args(["key", "key_option"]),
        ),
        group(
            clap::ArgGroup::new("object-value")
                .required(true)
                .args(["value", "file"]),
        ),
    )]
    Put {
        #[arg(
            long = "store",
            value_parser = NonEmptyStringValueParser::new(),
            help = "Name of the object store to put the object in",
            value_name = "OBJECT_STORE"
        )]
        store_name: String,

        #[arg(
            value_parser = NonEmptyStringValueParser::new(),
            help = "Key to store the object under",
            value_name = "KEY"
        )]
        key: Option<String>,
        #[arg(
            long = "key",
            value_parser = NonEmptyStringValueParser::new(),
            value_name = "KEY"
        )]
        key_option: Option<String>,

        #[arg(
            long,
            help = "Object contents, stored as UTF-8 bytes",
            value_name = "VALUE"
        )]
        value: Option<String>,
        #[arg(
            long,
            short,
            help = "File to read the object's contents from, or - for stdin",
            value_name = "PATH"
        )]
        file: Option<PathBuf>,

        #[arg(
            long,
            value_parser = parse_positive,
            help = "How long until the object expires (in seconds); omit to persist indefinitely \
                    (or until the store's cache TTL, if --ephemeral or --disable-persistence)",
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
            short = 'M',
            value_parser = parse_nonempty_key_value,
            help = "Metadata to store with the object, returned as a header when it's read. \
                    Example: -M KEY1=value_1 -M KEY2=value_2",
            value_name = "KEY=VALUE"
        )]
        metadata: Vec<(String, String)>,

        #[arg(
            long = "tag",
            short = 'T',
            value_parser = parse_nonempty_key_value,
            help = "Tag to attach to the object. Example: -T KEY1=value_1 -T KEY2=value_2",
            value_name = "KEY=VALUE"
        )]
        tags: Vec<(String, String)>,
    },

    #[command(
        about = "Get an object from a Momento object store",
        group(
            clap::ArgGroup::new("object-key")
                .required(true)
                .args(["key", "key_option"]),
        ),
    )]
    Get {
        #[arg(
            long = "store",
            value_parser = NonEmptyStringValueParser::new(),
            help = "Name of the object store to get the object from",
            value_name = "OBJECT_STORE"
        )]
        store_name: String,

        #[arg(
            value_parser = NonEmptyStringValueParser::new(),
            help = "Key of the object to get",
            value_name = "KEY"
        )]
        key: Option<String>,
        #[arg(
            long = "key",
            value_parser = NonEmptyStringValueParser::new(),
            value_name = "KEY"
        )]
        key_option: Option<String>,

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

    #[command(
        about = "Delete an object from a Momento object store",
        group(
            clap::ArgGroup::new("object-key")
                .required(true)
                .args(["key", "key_option"]),
        ),
    )]
    Delete {
        #[arg(
            long = "store",
            value_parser = NonEmptyStringValueParser::new(),
            help = "Name of the object store to delete the object from",
            value_name = "OBJECT_STORE"
        )]
        store_name: String,

        #[arg(
            value_parser = NonEmptyStringValueParser::new(),
            help = "Key of the object to delete",
            value_name = "KEY"
        )]
        key: Option<String>,
        #[arg(
            long = "key",
            value_parser = NonEmptyStringValueParser::new(),
            value_name = "KEY"
        )]
        key_option: Option<String>,
    },
}
