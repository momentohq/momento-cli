use futures::StreamExt;
use momento::{topics::Subscription, MomentoResult};

use crate::error::CliError;
use crate::utils::{
    client::get_topic_client,
    console::{console_data, console_info, output_info},
    user::{determine_cache_name, get_creds_for_profile},
};

async fn print_subscription(mut subscription: Subscription) -> MomentoResult<()> {
    while let Some(item) = subscription.next().await {
        match item.kind {
            momento::topics::ValueKind::Text(text) => console_data!("{text}"),
            momento::topics::ValueKind::Binary(binary) => {
                console_data!("{:?}", binary)
            }
        }
    }
    Ok(())
}

pub async fn run(
    api_key: Option<String>,
    endpoint: Option<String>,
    operation: momento_cli_opts::TopicCommand,
    args: momento_cli_opts::Momento,
) -> Result<(), CliError> {
    let creds = get_creds_for_profile(&args.profile).await?;
    let credential_provider = creds.override_and_authenticate(api_key, endpoint)?;

    let client = get_topic_client(credential_provider).await?;
    match operation {
        momento_cli_opts::TopicCommand::Publish {
            cache_name,
            topic,
            value,
        } => {
            let cache_name =
                determine_cache_name(&args.profile, "--cache", cache_name, None).await?;
            client
                .publish(cache_name, topic, value)
                .await
                .map_err(Into::<CliError>::into)?;
        }
        momento_cli_opts::TopicCommand::Subscribe { cache_name, topic } => {
            let cache_name =
                determine_cache_name(&args.profile, "--cache", cache_name, None).await?;
            let subscription = client.subscribe(cache_name, topic).await.map_err(|e| {
                CliError::new(format!(
                    "the subscription ended without receiving any values: {e:?}"
                ))
            })?;
            match print_subscription(subscription).await {
                Ok(_) => console_info!("The subscription ended"),
                Err(e) => {
                    output_info(&format!("The subscription ended: {}", e.message));
                    console_info!("detail: {}", e.message);
                    return Err(e.into());
                }
            }
        }
    }
    Ok(())
}
