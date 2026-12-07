use clap::Parser;
use clap::{builder::NonEmptyStringValueParser, value_parser};

use crate::utils::parse_to_json;

pub const ROLE_PERMISSIONS_SAMPLE: &str = r#"{
  "rules": [
    {
      "type": "account_management",
      "permissions": ["read", "list"]
    },
    {
      "type": "cache",
      "caches": { "name": "prod-cache" },
      "items": "*",
      "permissions": ["read", "write"]
    },
    {
      "type": "function",
      "functions": { "prefix": "webhook-" },
      "caches": { "name": "edge-app" },
      "permissions": ["invoke"]
    }
  ],
  "conditions": [
    {
      "ip_filter": {
        "allowed_cidr_ranges": ["10.0.0.0/8", "192.168.1.0/24", "2001:db8::/32"]
      }
    }
  ]
}"#;

#[derive(Debug, Parser, Clone)]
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
