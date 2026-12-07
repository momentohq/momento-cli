use clap::Parser;

const SIGNUP_DEPRECATED_MSG: &str =
    "*DECOMMISSIONED* Please go to the Momento Console (https://console.gomomento.com) to sign up.";

#[derive(Debug, Parser, Clone)]
pub enum AccountCommand {
    #[command(about = SIGNUP_DEPRECATED_MSG)]
    Signup {
        // We've kept these subcommands as options so that if someone calls one of them
        // they get a helpful error message to go to the console.
        #[command(subcommand)]
        signup_operation: Option<CloudSignupCommand>,
    },
}

#[derive(Debug, Parser, Clone)]
pub enum CloudSignupCommand {
    #[command(about = SIGNUP_DEPRECATED_MSG)]
    Gcp {
        #[arg(long, short)]
        email: Option<String>,
        #[arg(long, short)]
        region: Option<String>,
    },

    #[command(about = SIGNUP_DEPRECATED_MSG)]
    Aws {
        #[arg(long, short)]
        email: Option<String>,
        #[arg(long, short)]
        region: Option<String>,
    },
}
