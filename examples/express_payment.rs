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

/// EcoCash or OneMoney. Pass `onemoney` to charge OneMoney; the default is EcoCash.
#[tokio::main]
async fn main() -> Result<(), Box<dyn Error>> {
    let config: Config = envy::prefixed("PAYNOW_INTEGRATION_").from_env()?;
    let client = Client::new(config.id, config.key);
    let phone = "0771111111";
    let method = match env::args().nth(1).as_deref() {
        Some("onemoney") => Method::one_money(phone),
        Some("ecocash") | None => Method::eco_cash(phone),
        Some(other) => {
            return Err(format!("unknown method {other}; expected ecocash or onemoney").into());
        }
    };
    let reference = "c1dfbc5b-9e5b-40bf-846e-22006078a436";
    let amount = Decimal::new(30_000_00, 2);
    let result_url = Url::parse("https://example.net")?;
    let auth_email = "billing@example.com";
    let trace_id = Uuid::new_v4().simple().to_string();
    let mut payment = client.express_payment(
        method,
        reference,
        amount,
        &result_url,
        auth_email,
        &trace_id,
    );
    payment.auth_phone(phone).auth_name("Ada Lovelace");
    let response = payment.submit(&client).await?;
    if let Some(instructions) = response.instructions() {
        println!("instructions: {instructions}");
    }
    println!("poll: {}", response.poll_url());
    println!("paynow reference: {}", response.paynow_reference());
    Ok(())
}
