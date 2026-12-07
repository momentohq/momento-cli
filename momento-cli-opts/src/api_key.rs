use clap::Parser;
use clap::{builder::NonEmptyStringValueParser, value_parser};
use std::time::Duration;

use crate::utils::parse_date;
use chrono::NaiveDate;

#[derive(Debug, Parser, Clone)]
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

#[derive(Debug, Parser, Clone)]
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
