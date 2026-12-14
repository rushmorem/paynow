use paynow::payment::Submit;
use paynow::payment::express::Method;
use paynow::{ApiKey, Client};
use rust_decimal::Decimal;
use serde::Deserialize;
use std::error::Error;
use url::Url;
use uuid::Uuid;

#[derive(Deserialize, Debug)]
struct Config {
    id: u64,
    key: ApiKey,
}

/// InnBucks express checkout. Show the authorization code, or the deep link, to the customer.
#[tokio::main]
async fn main() -> Result<(), Box<dyn Error>> {
    let config: Config = envy::prefixed("PAYNOW_INTEGRATION_").from_env()?;
    let client = Client::new(config.id, config.key);
    let reference = "c1dfbc5b-9e5b-40bf-846e-22006078a436";
    let amount = Decimal::new(30_000_00, 2);
    let result_url = Url::parse("https://example.net")?;
    let trace_id = Uuid::new_v4().simple().to_string();
    let response = client
        .express_payment(
            Method::inn_bucks(),
            reference,
            amount,
            &result_url,
            "billing@example.com",
            &trace_id,
        )
        .submit(&client)
        .await?;
    if let Some(code) = response.authorization_code() {
        println!("authorization code: {code}");
    }
    if let Some(expires) = response.authorization_expires() {
        println!("expires: {expires}");
    }
    if let Some(link) = response.inn_bucks_deep_link() {
        println!("deep link: {link}");
    }
    println!("poll: {}", response.poll_url());
    Ok(())
}
