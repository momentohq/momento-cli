use clap::builder::NonEmptyStringValueParser;
use clap::Parser;

#[derive(Debug, Parser, Clone)]
pub enum TopicCommand {
    /// Publish a value to all subscribers of a topic.
    #[command()]
    Publish {
        #[arg(
            long = "cache",
            value_parser = NonEmptyStringValueParser::new(),
            help = "Name of the Serverless Cache (legacy) you want to use as your topic namespace [default: your profile's default cache]",
            value_name = "CACHE"
        )]
        cache_name: Option<String>,

        #[arg(help = "Name of the topic you want to publish to")]
        topic: String,
        #[arg(help = "String message value to publish")]
        value: String,
    },

    /// Subscribe to messages coming in on a topic.
    #[command()]
    Subscribe {
        #[arg(
            long = "cache",
            value_parser = NonEmptyStringValueParser::new(),
            help = "Name of the Serverless Cache (legacy) you want to use as your topic namespace [default: your profile's default cache]",
            value_name = "CACHE"
        )]
        cache_name: Option<String>,

        #[arg(help = "Name of the topic you want to subscribe to")]
        topic: String,
    },
}
