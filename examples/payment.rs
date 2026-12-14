use paynow::payment::Submit;
use paynow::{ApiKey, Client};
use rust_decimal::Decimal;
use serde::Deserialize;
use std::error::Error;
use url::Url;

#[derive(Deserialize, Debug)]
struct Config {
    id: u64,
    key: ApiKey,
}

#[tokio::main]
async fn main() -> Result<(), Box<dyn Error>> {
    let config: Config = envy::prefixed("PAYNOW_INTEGRATION_").from_env()?;
    let client = Client::new(config.id, config.key);
    let reference = "c1dfbc5b-9e5b-40bf-846e-22006078a436";
    let amount = Decimal::new(3141874, 2);
    let return_url = Url::parse("https://example.net")?;
    let result_url = Url::parse("https://example.net")?;
    let mut payment = client.payment(reference, amount, &return_url, &result_url);
    payment
        .auth_email("billing@example.com")
        .auth_phone("0771111111")
        .auth_name("Ada Lovelace")
        .additional_info("Order 123")
        .tokenize(true);
    let response = payment.submit(&client).await?;
    println!("browser: {}", response.browser_url());
    println!("poll: {}", response.poll_url());
    if let Some(reference) = response.paynow_reference() {
        println!("paynow reference: {reference}");
    }
    Ok(())
}
