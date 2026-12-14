use paynow::payment::Submit;
use paynow::payment::express::Method;
use paynow::{ApiKey, Client};
use rust_decimal::Decimal;
use serde::Deserialize;
use std::env;
use std::error::Error;
use url::Url;
use uuid::Uuid;

#[derive(Deserialize, Debug)]
struct Config {
    id: u64,
    key: ApiKey,
}

/// Charge a token saved from an earlier `tokenize = true` payment.
///
/// `PAYNOW_TOKEN` is that token. Pass `zimswitch` to charge Zimswitch; the default is Visa/Mastercard.
#[tokio::main]
async fn main() -> Result<(), Box<dyn Error>> {
    let config: Config = envy::prefixed("PAYNOW_INTEGRATION_").from_env()?;
    let client = Client::new(config.id, config.key);
    let token = env::var("PAYNOW_TOKEN")?;
    let method = match env::args().nth(1).as_deref() {
        Some("zimswitch") => Method::zimswitch(&token),
        Some("vmc") | None => Method::vmc(&token),
        Some(other) => {
            return Err(format!("unknown method {other}; expected vmc or zimswitch").into());
        }
    };
    let reference = "c1dfbc5b-9e5b-40bf-846e-22006078a436";
    let amount = Decimal::new(30_000_00, 2);
    let result_url = Url::parse("https://example.net")?;
    let trace_id = Uuid::new_v4().simple().to_string();
    let response = client
        .express_payment(
            method,
            reference,
            amount,
            &result_url,
            "billing@example.com",
            &trace_id,
        )
        .submit(&client)
        .await?;
    println!("poll: {}", response.poll_url());
    println!("paynow reference: {}", response.paynow_reference());
    Ok(())
}
