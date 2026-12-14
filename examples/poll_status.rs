use paynow::payment::{Response, Submit};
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
    let response = initiate_payment(&client).await?;
    let update = client.poll_status(response.take_poll_url()).await?;
    println!("status: {}", update.status());
    if let Some(token) = update.token() {
        println!("token: {} expires {}", token.token(), token.expiry());
    }
    if let Some(instrument) = update.instrument() {
        println!("channel: {:?}", instrument.channel());
        println!("instrument: {:?}", instrument.instrument());
        println!("name: {:?}", instrument.name());
        println!("nationality: {:?}", instrument.nationality());
        println!("approval code: {:?}", instrument.reference());
    }
    Ok(())
}

async fn initiate_payment(client: &Client) -> Result<Response, Box<dyn Error>> {
    let reference = "c1dfbc5b-9e5b-40bf-846e-22006078a436";
    let amount = Decimal::new(3141874, 2);
    let return_url = Url::parse("https://example.net")?;
    let result_url = Url::parse("https://example.net")?;
    let mut payment = client.payment(reference, amount, &return_url, &result_url);
    payment.auth_email("billing@example.com").tokenize(true);
    let response = payment.submit(client).await?;
    Ok(response)
}
