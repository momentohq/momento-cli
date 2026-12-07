use clap::builder::NonEmptyStringValueParser;
use clap::Parser;

#[derive(Debug, Parser, Clone)]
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
