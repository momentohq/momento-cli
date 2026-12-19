use clap::builder::NonEmptyStringValueParser;
use clap::Parser;

use crate::utils::parse_positive;

#[derive(Debug, Parser, Clone)]
pub enum CacheCommand {
    #[command(
        about = "Create a Serverless Cache (legacy)",
        group(
            clap::ArgGroup::new("cache-name")
                .required(true)
                .args([
                    "cache_name",
                    "cache_name_option",
                    "cache_name_option_for_backward_compatibility",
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
        cache_name_option: Option<String>,
        #[arg(
            long = "name",
            value_parser = NonEmptyStringValueParser::new(),
            value_name = "CACHE"
        )]
        cache_name_option_for_backward_compatibility: Option<String>,
    },

    #[command(
        about = "Set your default Serverless Cache (legacy)",
        group(
            clap::ArgGroup::new("cache-name")
                .required(true)
                .args(["cache_name", "cache_name_option"]),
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
        cache_name_option: Option<String>,

        #[arg(
            long,
            alias = "ttl", // for backward compatibility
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
                    "cache_name_option",
                    "cache_name_option_for_backward_compatibility",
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
        cache_name_option: Option<String>,
        #[arg(
            long = "name",
            value_parser = NonEmptyStringValueParser::new(),
            value_name = "CACHE"
        )]
        cache_name_option_for_backward_compatibility: Option<String>,
    },

    #[command(about = "List all your Serverless Caches (legacy)")]
    List {},

    #[command(
        about = "Flush all contents from a Serverless Cache (legacy)",
        group(
            clap::ArgGroup::new("cache-name")
                .required(true)
                .args(["cache_name", "cache_name_option"])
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
        cache_name_option: Option<String>,
    },

    #[command(
        about = "Store an item in a Serverless Cache (legacy)",
        group(
            clap::ArgGroup::new("cache-key")
                .required(true)
                .args(["key", "key_option"]),
        ),
        group(
            clap::ArgGroup::new("cache-value")
                .required(true)
                .args(["value", "value_option"]),
        ),
        group(
            clap::ArgGroup::new("cache-name")
                .args(["cache_name", "cache_name_option_for_backward_compatibility"]),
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
        cache_name_option_for_backward_compatibility: Option<String>,

        // TODO: Add support for non-string key-value
        #[arg(help = "Cache key under which to store the value")]
        key: Option<String>,
        #[arg(long = "key", value_name = "KEY")]
        key_option: Option<String>,

        #[arg(help = "Cache value to store under the key. This will be stored as UTF-8 bytes.")]
        value: Option<String>,
        #[arg(long = "value", value_name = "VALUE")]
        value_option: Option<String>,

        #[arg(
            long,
            alias = "ttl", // for backward compatibility
            help = "Max time that the item will be stored in cache (in seconds) [default: your profile's default TTL]"
        )]
        ttl_seconds: Option<u64>,
    },

    #[command(
        about = "Get an item from a Serverless Cache (legacy)",
        group(
            clap::ArgGroup::new("cache-key")
                .required(true)
                .args(["key", "key_option"]),
        ),
        group(
            clap::ArgGroup::new("cache-name")
                .args(["cache_name", "cache_name_option_for_backward_compatibility"]),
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
        cache_name_option_for_backward_compatibility: Option<String>,

        // TODO: Add support for non-string key-value
        #[arg(help = "Cache key under which to store the value")]
        key: Option<String>,
        #[arg(long = "key", value_name = "KEY")]
        key_option: Option<String>,
    },

    #[command(
        about = "Delete an item from a Serverless Cache (legacy)",
        group(
            clap::ArgGroup::new("cache-key")
                .required(true)
                .args(["key", "key_option"]),
        ),
        group(
            clap::ArgGroup::new("cache-name")
                .args(["cache_name", "cache_name_option_for_backward_compatibility"]),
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
        cache_name_option_for_backward_compatibility: Option<String>,

        // TODO: Add support for non-string key-value
        #[arg(help = "Cache key to delete")]
        key: Option<String>,
        #[arg(long = "key", value_name = "KEY")]
        key_option: Option<String>,
    },
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn test_set_accepts_ttl_seconds_and_legacy_ttl() {
        for option in ["--ttl-seconds", "--ttl"] {
            match CacheCommand::try_parse_from(["cache", "set", "key", "value", option, "60"]) {
                Ok(CacheCommand::Set { ttl_seconds, .. }) => assert_eq!(ttl_seconds, Some(60)),
                other => panic!("unexpected result for {option}: {other:?}"),
            }
        }
    }

    #[test]
    fn test_set_default_accepts_ttl_seconds_and_legacy_ttl() {
        for option in ["--ttl-seconds", "--ttl"] {
            match CacheCommand::try_parse_from(["cache", "set-default", "my-cache", option, "60"]) {
                Ok(CacheCommand::SetDefault { ttl_seconds, .. }) => assert_eq!(ttl_seconds, 60),
                other => panic!("unexpected result for {option}: {other:?}"),
            }
        }
    }
}
