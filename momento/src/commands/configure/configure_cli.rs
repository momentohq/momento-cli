use log::warn;
use tokio::fs;

use crate::utils::ini_config::update_credentials_profile;
use crate::{
    config::Credentials,
    error::CliError,
    utils::{
        console::console_info,
        file::{
            ensure_file_exists_and_get_contents, get_credentials_file_path, get_momento_config_dir,
            prompt_user_for_input, trim_file_contents, write_to_file,
        },
        ini_config::{create_new_credentials_profile, does_profile_name_exist},
        user::{determine_endpoint, get_creds_for_profile},
    },
};

pub async fn configure_momento(
    profile_name: &str,
    api_key_and_endpoint: bool,
    disposable_token: bool,
) -> Result<(), CliError> {
    let credentials =
        prompt_user_for_creds(profile_name, api_key_and_endpoint, disposable_token).await?;

    save_credentials_profile(profile_name, credentials).await
}

async fn save_credentials_profile(
    profile_name: &str,
    credentials: Credentials,
) -> Result<(), CliError> {
    // Validate the credentials before touching the filesystem, so an invalid
    // token does not create or overwrite the credentials file (#284).
    credentials.override_and_authenticate(None, None)?;

    let momento_dir = get_momento_config_dir()?;
    let credentials_file_path = get_credentials_file_path()?;

    match fs::create_dir_all(momento_dir).await {
        Ok(_) => (),
        Err(e) => return Err(CliError::new(format!("failed to create directory: {e}"))),
    };
    let creds_file_contents = ensure_file_exists_and_get_contents(&credentials_file_path).await?;
    let new_creds_file_contents =
        add_or_update_credentials_profile(profile_name, credentials.clone(), creds_file_contents)?;
    write_to_file(&credentials_file_path, new_creds_file_contents).await?;

    console_info!("");
    console_info!("{profile_name} successfully created or updated");

    Ok(())
}

async fn prompt_user_for_creds(
    profile_name: &str,
    api_key_and_endpoint: bool,
    disposable_token: bool,
) -> Result<Credentials, CliError> {
    if api_key_and_endpoint && disposable_token {
        warn!(
            "Both --api-key-and-endpoint and --disposable-token were provided. Proceeding with --api-key-and-endpoint."
        );
    }
    if api_key_and_endpoint {
        return prompt_user_for_api_key_v2().await;
    }
    if disposable_token {
        return prompt_user_for_disposable_token().await;
    }

    if let Ok(existing_creds) = get_creds_for_profile(profile_name).await {
        console_info!(
            "Found existing credentials for profile '{}', do you wish to use those values? (y/n)",
            profile_name
        );
        let use_existing = prompt_user_for_input("Use existing credentials", "y", false).await?;
        if use_existing.to_lowercase() == "y" || use_existing.to_lowercase() == "yes" {
            return Ok(existing_creds);
        }
    }

    console_info!("\n");
    let v2_or_disposable_token = prompt_user_for_input(
        "Are you setting a [1] v2 API key or [2] disposable auth token or legacy v1 API key?",
        "1",
        false,
    )
    .await?;
    if v2_or_disposable_token.trim() == "2" {
        prompt_user_for_disposable_token().await
    } else {
        prompt_user_for_api_key_v2().await
    }
}

async fn prompt_user_for_api_key_v2() -> Result<Credentials, CliError> {
    console_info!("\n");
    console_info!("Please paste your Momento API Key v2 and endpoint.");
    console_info!("  - If you do not have an API Key, use the Momento Console (https://console.gomomento.com) to generate one.");
    console_info!("  - If you do not already know what endpoint to connect to, please refer to https://docs.momentohq.com/platform/regions#resp-and-sdk-endpoints to select an appropriate endpoint.");
    console_info!(
        "  - Windows users: if CTRL-V does not work, try right-click or SHIFT-INSERT to paste."
    );
    console_info!("");

    let api_key_v2 = prompt_user_for_input("API Key", "", true).await?;
    let endpoint_input = prompt_user_for_input("Endpoint", "", false).await?;
    let endpoint = determine_endpoint(endpoint_input.clone());
    if endpoint != endpoint_input {
        console_info!("Using endpoint {endpoint}\n");
    }

    Ok(Credentials::ApiKeyV2(api_key_v2, endpoint))
}

async fn prompt_user_for_disposable_token() -> Result<Credentials, CliError> {
    console_info!("\n");
    console_info!("Please paste your Momento disposable auth token or legacy v1 API key.");
    console_info!("  - If you do not have a token, use a Momento SDK that supports GenerateDisposableToken to create one (https://docs.momentohq.com/topics/api-reference/auth#generatedisposabletoken).");
    console_info!(
        "  - Windows users: if CTRL-V does not work, try right-click or SHIFT-INSERT to paste."
    );
    console_info!("");

    let token = prompt_user_for_input("Disposable Auth Token", "", true).await?;

    Ok(Credentials::DisposableToken(token))
}

fn add_or_update_credentials_profile(
    profile_name: &str,
    credentials: Credentials,
    file_contents: Vec<String>,
) -> Result<Vec<String>, CliError> {
    let trimmed_file_contents = trim_file_contents(file_contents);
    // If profile_name does not exist yet, add new profile and token value
    if !does_profile_name_exist(&trimmed_file_contents, profile_name) {
        Ok(add_new_credentials_profile(
            credentials,
            profile_name,
            trimmed_file_contents,
        ))
    } else {
        // If profile_name already exists, update token value
        update_credentials_profile(profile_name, &trimmed_file_contents, credentials)
    }
}

fn add_new_credentials_profile(
    credentials: Credentials,
    profile_name: &str,
    current_file_content: Vec<String>,
) -> Vec<String> {
    let new_profile = create_new_credentials_profile(profile_name, credentials);
    if current_file_content.is_empty() {
        new_profile
    } else {
        [current_file_content, vec!["\n".to_string()], new_profile].concat()
    }
}

#[cfg(test)]
mod tests {
    use crate::commands::configure::configure_cli::add_or_update_credentials_profile;
    use crate::config::Credentials;

    fn test_file_content(untrimmed_file_contents: &str) -> String {
        format!("{}\n", untrimmed_file_contents.trim())
    }

    fn test_content_to_lines(file_contents: &str) -> Vec<String> {
        file_contents
            .trim()
            .split('\n')
            .map(|line| line.to_string())
            .collect()
    }

    #[test]
    fn add_or_update_credentials_profile_no_existing_file_disposable_token() {
        let existing_content = vec![];
        let updated = add_or_update_credentials_profile(
            "default",
            Credentials::DisposableToken("awesome-token".to_string()),
            existing_content,
        )
        .expect("d'oh");
        let expected = test_file_content(
            "
[default]
token=awesome-token
        ",
        );
        assert_eq!(expected.trim_end(), updated.join("\n"));
    }

    #[test]
    fn add_or_update_credentials_profile_no_existing_file_v2_api_key() {
        let existing_content = vec![];
        let updated = add_or_update_credentials_profile(
            "default",
            Credentials::ApiKeyV2(
                "awesome-api-key".to_string(),
                "awesome-endpoint".to_string(),
            ),
            existing_content,
        )
        .expect("d'oh");
        let expected = test_file_content(
            "
[default]
api_key_v2=awesome-api-key
endpoint=awesome-endpoint
        ",
        );
        assert_eq!(expected.trim_end(), updated.join("\n"));
    }

    #[test]
    fn add_or_update_credentials_profile_empty_existing_file() {
        let existing_content = test_content_to_lines("");
        let updated = add_or_update_credentials_profile(
            "default",
            Credentials::DisposableToken("awesome-token".to_string()),
            existing_content,
        )
        .expect("d'oh");
        let expected = test_file_content(
            "
[default]
token=awesome-token
        ",
        );
        assert_eq!(expected.trim_end(), updated.join("\n"));
    }

    #[test]
    fn add_or_update_credentials_profile_existing_file_existing_profile_same_token() {
        let existing_content = test_content_to_lines(
            "
[default]
token=old-token
        ",
        );
        let updated1 = format!(
            "{}\n",
            add_or_update_credentials_profile(
                "default",
                Credentials::DisposableToken("old-token".to_string()),
                existing_content
            )
            .expect("d'oh")
            .join("\n")
        );
        let updated2 = add_or_update_credentials_profile(
            "default",
            Credentials::DisposableToken("old-token".to_string()),
            test_content_to_lines(&updated1),
        )
        .expect("d'oh");
        let expected = test_file_content(
            "
[default]
token=old-token
        ",
        );
        assert_eq!(expected.trim_end(), updated2.join("\n"));
    }

    #[test]
    fn add_or_update_credentials_profile_existing_file_existing_profile_new_token() {
        let existing_content = test_content_to_lines(
            "
[default]
token=old-token
        ",
        );
        let updated = add_or_update_credentials_profile(
            "default",
            Credentials::DisposableToken("awesome-token".to_string()),
            existing_content,
        )
        .expect("d'oh");
        let expected = test_file_content(
            "
[default]
token=awesome-token
        ",
        );
        assert_eq!(expected.trim_end(), updated.join("\n"));
    }

    #[test]
    fn add_or_update_credentials_profile_existing_token_is_empty() {
        let existing_content = test_content_to_lines(
            "
[default]
token=
        ",
        );
        let updated = add_or_update_credentials_profile(
            "default",
            Credentials::DisposableToken("awesome-token".to_string()),
            existing_content,
        )
        .expect("d'oh");
        let expected = test_file_content(
            "
[default]
token=awesome-token
        ",
        );
        assert_eq!(expected.trim_end(), updated.join("\n"));
    }
}

#[cfg(test)]
mod save_credentials_tests {
    use super::save_credentials_profile;
    use crate::config::{Credentials, ENV_VAR_NAME_MOMENTO_CONFIG_DIR};
    use std::path::PathBuf;
    use std::sync::Mutex;

    // MOMENTO_CONFIG_DIR is process-wide, so these tests must not overlap.
    static ENV_LOCK: Mutex<()> = Mutex::new(());

    struct ConfigDir {
        _guard: std::sync::MutexGuard<'static, ()>,
        _dir: tempdir::TempDir,
        path: PathBuf,
    }

    impl ConfigDir {
        fn new() -> Self {
            let guard = ENV_LOCK.lock().unwrap_or_else(|e| e.into_inner());
            let dir = tempdir::TempDir::new("momento-configure-test").expect("temp dir");
            let path = dir.path().join("momento");
            // SAFETY: guarded by ENV_LOCK so no other test reads or writes the variable concurrently.
            unsafe { std::env::set_var(ENV_VAR_NAME_MOMENTO_CONFIG_DIR, &path) };
            Self {
                _guard: guard,
                _dir: dir,
                path,
            }
        }
    }

    impl Drop for ConfigDir {
        fn drop(&mut self) {
            unsafe { std::env::remove_var(ENV_VAR_NAME_MOMENTO_CONFIG_DIR) };
        }
    }

    #[tokio::test]
    async fn invalid_token_does_not_create_credentials_file() {
        let config_dir = ConfigDir::new();
        let result = save_credentials_profile(
            "default",
            Credentials::DisposableToken("not-a-valid-token".to_string()),
        )
        .await;
        assert!(result.is_err(), "invalid token should fail validation");
        assert!(
            !config_dir.path.exists(),
            "config directory should not be created for an invalid token"
        );
    }

    #[tokio::test]
    async fn invalid_token_does_not_overwrite_existing_credentials() {
        let config_dir = ConfigDir::new();
        std::fs::create_dir_all(&config_dir.path).expect("create config dir");
        let creds = config_dir.path.join("credentials");
        let original = "[default]\ntoken=existing-token\n";
        std::fs::write(&creds, original).expect("write credentials");

        let result = save_credentials_profile(
            "default",
            Credentials::DisposableToken("not-a-valid-token".to_string()),
        )
        .await;
        assert!(result.is_err(), "invalid token should fail validation");
        assert_eq!(
            std::fs::read_to_string(&creds).expect("read credentials"),
            original,
            "existing credentials should be left unchanged"
        );
    }
}
