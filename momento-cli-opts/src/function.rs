use clap::builder::NonEmptyStringValueParser;
use clap::Parser;

use crate::utils::parse_key_value;

#[derive(Debug, Parser, Clone)]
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
            value_parser = parse_key_value::<String, String>,
            help = "Environment variables to provide to your function. Example: -E KEY1=value_1 -E KEY2=value_2",
            value_name = "KEY=VALUE"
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
