use paynow::payment::Submit;
use paynow::payment::express::Method;
use paynow::{ApiKey, Client};
use rust_decimal::Decimal;
use serde::Deserialize;
use std::error::Error;
use std::io::{BufRead, stdin};
use url::Url;
use uuid::Uuid;

#[derive(Deserialize, Debug)]
struct Config {
    id: u64,
    key: ApiKey,
}

/// O'mari express checkout. Paynow texts an OTP; this reads it and submits it.
#[tokio::main]
async fn main() -> Result<(), Box<dyn Error>> {
    let config: Config = envy::prefixed("PAYNOW_INTEGRATION_").from_env()?;
    let client = Client::new(config.id, config.key);
    let phone = "0771111111";
    let reference = "c1dfbc5b-9e5b-40bf-846e-22006078a436";
    let amount = Decimal::new(30_000_00, 2);
    let result_url = Url::parse("https://example.net")?;
    let trace_id = Uuid::new_v4().simple().to_string();
    let mut payment = client.express_payment(
        Method::omari(phone),
        reference,
        amount,
        &result_url,
        "billing@example.com",
        &trace_id,
    );
    payment.auth_phone(phone);
    let response = payment.submit(&client).await?;
    if let Some(reference) = response.otp_reference() {
        println!("otp reference: {reference}");
    }
    let remote_otp_url = response
        .remote_otp_url()
        .ok_or("Paynow did not return a remote OTP URL")?;
    println!("enter the OTP from SMS:");
    let mut otp = String::new();
    stdin().lock().read_line(&mut otp)?;
    let update = client.submit_otp(remote_otp_url, otp.trim()).await?;
    println!("status: {}", update.status());
    Ok(())
}
