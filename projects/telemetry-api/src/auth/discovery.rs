use reqwest::Client;
use serde::Deserialize;

const DISCOVERY_PATH: &str = "/.well-known/openid-configuration";

#[derive(Deserialize)]
pub struct Discovery {
    pub issuer: String,
    pub jwks_uri: String,
}

impl Discovery {
    pub async fn fetch(client: &Client, issuer: &str) -> Result<Discovery, reqwest::Error> {
        let url = format!("{issuer}{DISCOVERY_PATH}");
        client
            .get(url)
            .send()
            .await?
            .error_for_status()?
            .json()
            .await
    }
}
