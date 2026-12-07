use super::utils::{
    call_store_api, call_store_delete_api, call_store_list_api, ListObjectStoresResponse,
    ObjectStore, ObjectStorePersistence, ObjectStoreResponse, ObjectStoreUpdate,
};
use crate::utils::http::{
    unexpectedly_empty_success_from_api,
    MomentoHttpResponse::{Parsed, Unparseable},
};
use crate::{error::CliError, utils::console::console_data};

use http::Method;
use serde_json;

pub async fn create_store(
    api_endpoint: String,
    auth_token: String,
    pool_name: String,
    store_name: String,
    cache_ttl_millis: u64,
    persistence: ObjectStorePersistence,
) -> Result<(), CliError> {
    let data = serde_json::to_value(ObjectStore {
        pool_name,
        persistence,
        cache_ttl_millis,
    })?;
    match call_store_api(
        Method::POST,
        api_endpoint,
        auth_token,
        store_name.clone(),
        Some(data),
    )
    .await?
    {
        Parsed(object_store) => {
            console_data!("Creating object store!\n\n{object_store}");
        }
        Unparseable(response_text) => {
            console_data!("Attempting to create object store!");
            if !response_text.is_empty() {
                console_data!("\n\n{response_text}");
            }
        }
    };
    Ok(())
}

pub async fn describe_store(
    api_endpoint: String,
    auth_token: String,
    name: String,
) -> Result<(), CliError> {
    match call_store_api(Method::GET, api_endpoint, auth_token, name, None).await? {
        Parsed(object_store) => {
            console_data!("Your object store:\n\n{object_store}");
        }
        Unparseable(response_text) => {
            if response_text.is_empty() {
                return Err(unexpectedly_empty_success_from_api());
            } else {
                console_data!("Couldn't parse object store:\n\n{response_text}");
            }
        }
    };
    Ok(())
}

/// The object store's current details, for filling in what an update leaves unspecified.
pub async fn fetch_store(
    endpoint: String,
    auth_token: String,
    name: String,
) -> Result<ObjectStoreResponse, CliError> {
    match call_store_api(Method::GET, endpoint, auth_token, name.clone(), None).await? {
        Parsed(object_store) => Ok(object_store),
        Unparseable(response_text) => Err(CliError::new(format!(
            "Couldn't read the current details of object store {name}"
        ))
        .with_details(response_text)),
    }
}

pub async fn update_store(
    api_endpoint: String,
    auth_token: String,
    store_name: String,
    cache_ttl_millis: Option<u64>,
    persistence: Option<ObjectStorePersistence>,
) -> Result<(), CliError> {
    let data = serde_json::json!(ObjectStoreUpdate {
        cache_ttl_millis,
        persistence
    }); // TODO
    match call_store_api(
        Method::PATCH,
        api_endpoint,
        auth_token,
        store_name,
        Some(data),
    )
    .await?
    {
        Parsed(object_store) => {
            console_data!("Updating object store!\n\n{object_store}");
        }
        Unparseable(response_text) => {
            console_data!("Attempting to update object store!");
            if !response_text.is_empty() {
                console_data!("\n\n{response_text}");
            }
        }
    };
    Ok(())
}

pub async fn delete_store(
    endpoint: String,
    auth_token: String,
    store_name: String,
) -> Result<(), CliError> {
    let response_text = call_store_delete_api(endpoint, auth_token, store_name.clone()).await?;
    console_data!("Deleting object store {store_name}! {response_text}");
    Ok(())
}

pub async fn list_stores(api_endpoint: String, auth_token: String) -> Result<(), CliError> {
    let response = call_store_list_api(api_endpoint, auth_token).await?;
    match response {
        Parsed(ListObjectStoresResponse { object_stores }) => {
            if object_stores.is_empty() {
                console_data!("No object stores found");
            } else {
                console_data!("Object stores:");
                object_stores.iter().for_each(|object_store| {
                    console_data!("\n{object_store}");
                });
            }
        }
        Unparseable(response_text) => {
            if response_text.is_empty() {
                // If truly an empty list, we'd have received `object_stores: []`
                return Err(unexpectedly_empty_success_from_api());
            } else {
                console_data!("Couldn't parse list of object stores:\n\n{response_text}");
            }
        }
    };
    Ok(())
}
