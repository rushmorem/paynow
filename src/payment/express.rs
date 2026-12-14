//! Express checkout messages.
//!
//! Express checkout charges a wallet or a previously tokenized card without
//! redirecting the customer to Paynow. Supported methods are EcoCash,
//! OneMoney, InnBucks, O'mari, Visa/Mastercard, and Zimswitch.

macro_rules! concat_express_payment {
    ($name:expr, $payment:expr, $method_args:expr) => {
        format_args!(
            "{name}{payment}{phone}{token}",
            name = $name,
            payment = concat_payment!($payment.payment),
            phone = $method_args.phone,
            token = $method_args.token,
        )
    };
}

use super::Submit;
use super::error::Error as PaymentError;
use crate::{Client, Error, Hash, Payload, status};
use secrecy::SecretBox;
use serde::{Deserialize, Serialize};
use url::Url;

/// Deep link that opens the InnBucks app on the authorization code.
const INNBUCKS_DEEP_LINK_PREFIX: &str = "com.innbucks.customer://purchase?paymentToken=";

/// Payment method
#[derive(Debug, Clone, Serialize)]
#[serde(untagged)]
pub enum Method<'a> {
    EcoCash { phone: &'a str },
    OneMoney { phone: &'a str },
    InnBucks,
    Omari { phone: &'a str },
    VisaMastercard { token: &'a str },
    Zimswitch { token: &'a str },
}

impl<'a> Method<'a> {
    fn name(&self) -> &'static str {
        match self {
            Method::EcoCash { .. } => "ecocash",
            Method::OneMoney { .. } => "onemoney",
            Method::InnBucks => "innbucks",
            Method::Omari { .. } => "omari",
            Method::VisaMastercard { .. } => "vmc",
            Method::Zimswitch { .. } => "zimswitch",
        }
    }

    /// EcoCash wallet. Paynow pushes a USSD prompt to `phone`.
    #[must_use]
    pub fn eco_cash(phone: &'a str) -> Self {
        Method::EcoCash { phone }
    }

    /// OneMoney wallet. Paynow pushes a USSD prompt to `phone`.
    #[must_use]
    pub fn one_money(phone: &'a str) -> Self {
        Method::OneMoney { phone }
    }

    /// InnBucks. The response carries an authorization code the customer pays with.
    #[must_use]
    pub fn inn_bucks() -> Self {
        Method::InnBucks
    }

    /// O'mari wallet. Paynow texts an OTP to `phone`; submit it with [`crate::Client::submit_otp`].
    #[must_use]
    pub fn omari(phone: &'a str) -> Self {
        Method::Omari { phone }
    }

    /// Visa or Mastercard, charged with a token from an earlier `tokenize=true` payment.
    #[must_use]
    pub fn vmc(token: &'a str) -> Self {
        Method::VisaMastercard { token }
    }

    /// Zimswitch, charged with a token from an earlier `tokenize=true` payment.
    #[must_use]
    pub fn zimswitch(token: &'a str) -> Self {
        Method::Zimswitch { token }
    }
}

#[derive(Default)]
struct MethodArgs<'a> {
    phone: &'a str,
    token: &'a str,
}

impl<'a> From<&'a Method<'a>> for MethodArgs<'a> {
    fn from(method: &'a Method<'a>) -> Self {
        match method {
            Method::EcoCash { phone } | Method::OneMoney { phone } | Method::Omari { phone } => {
                Self {
                    phone,
                    ..Default::default()
                }
            }
            Method::InnBucks => Self::default(),
            Method::VisaMastercard { token } | Method::Zimswitch { token } => Self {
                token,
                ..Default::default()
            },
        }
    }
}

/// Payment message
#[derive(Debug, Clone, Serialize)]
pub struct Payment<'a> {
    #[serde(flatten)]
    pub(crate) payment: super::Payment<'a>,
    #[serde(flatten)]
    pub(crate) method: Method<'a>,
}

impl<'a> Payment<'a> {
    /// Set additional info
    pub fn additional_info(&mut self, info: &'a str) -> &mut Self {
        self.payment.additional_info = Some(info);
        self
    }

    /// Set tokenize
    pub fn tokenize(&mut self, tokenize: bool) -> &mut Self {
        self.payment.tokenize = Some(tokenize);
        self
    }

    /// Set the customer's mobile number for this payment session
    pub fn auth_phone(&mut self, phone: &'a str) -> &mut Self {
        self.payment.auth_phone = Some(phone);
        self
    }

    /// Set the customer's name for this payment session
    pub fn auth_name(&mut self, name: &'a str) -> &mut Self {
        self.payment.auth_name = Some(name);
        self
    }
}

impl Submit for &'_ Payment<'_> {
    type Response = Response;

    async fn submit(self, client: &Client) -> Result<Self::Response, Error> {
        #[derive(Debug, Clone, Serialize)]
        struct Msg<'a> {
            method: &'static str,
            #[serde(flatten)]
            payment: &'a Payment<'a>,
            hash: SecretBox<Hash>,
        }
        let endpoint = client
            .base
            .join("remotetransaction")
            .map_err(Error::InvalidExpressPaymentUrl)?;
        let payload = Msg {
            method: self.method.name(),
            hash: client.hash(concat_express_payment!(
                self.method.name(),
                self,
                MethodArgs::from(&self.method)
            )),
            payment: self,
        };
        let res: Response = client
            .submit(endpoint, Payload::Form(&payload))
            .await
            .map_err(|err| match err {
                Error::UnexpectedResponse(error, msg) => {
                    match serde_urlencoded::from_str::<'_, super::error::Response>(&msg) {
                        Ok(res) => match PaymentError::from(res) {
                            PaymentError::InvalidId => Error::InvalidId(client.id),
                            PaymentError::AmountOverflow => {
                                Error::AmountOverflow(self.payment.amount)
                            }
                            PaymentError::InvalidAmount => {
                                Error::InvalidAmount(self.payment.amount)
                            }
                            PaymentError::InsufficientBalance => Error::InsufficientBalance,
                            PaymentError::Response(msg) => {
                                Error::Response(reqwest::StatusCode::OK, msg)
                            }
                        },
                        Err(..) => Error::UnexpectedResponse(error, msg),
                    }
                }
                error => error,
            })?;
        Ok(res)
    }
}

/// Paynow response
#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct Response {
    status: status::Ok,
    #[serde(default)]
    instructions: String,
    #[serde(rename = "paynowreference")]
    paynow_reference: u64,
    #[serde(rename = "pollurl")]
    poll_url: Url,
    /// InnBucks authorization code. Show this to the customer, or as a QR code.
    #[serde(default, rename = "authorizationcode")]
    authorization_code: Option<String>,
    /// InnBucks authorization expiry, `d-MMM-yyyy HH:mm`.
    #[serde(default, rename = "authorizationexpires")]
    authorization_expires: Option<String>,
    /// O'mari OTP reference. Show this to the customer with the OTP prompt.
    #[serde(default, rename = "otpreference")]
    otp_reference: Option<String>,
    /// Where to POST the O'mari OTP the customer received by SMS.
    #[serde(default, rename = "remoteotpurl")]
    remote_otp_url: Option<Url>,
    hash: SecretBox<Hash>,
}

impl Response {
    /// Instructions for the customer, when Paynow sent any
    #[must_use]
    pub fn instructions(&self) -> Option<&str> {
        if self.instructions.is_empty() {
            None
        } else {
            Some(&self.instructions)
        }
    }

    /// Consume instructions
    #[must_use]
    pub fn take_instructions(self) -> String {
        self.instructions
    }

    /// Get Paynow reference
    #[must_use]
    pub fn paynow_reference(&self) -> u64 {
        self.paynow_reference
    }

    /// Get poll URL
    #[must_use]
    pub fn poll_url(&self) -> &Url {
        &self.poll_url
    }

    /// Consume poll URL
    #[must_use]
    pub fn take_poll_url(self) -> Url {
        self.poll_url
    }

    /// InnBucks authorization code
    #[must_use]
    pub fn authorization_code(&self) -> Option<&str> {
        self.authorization_code.as_deref()
    }

    /// InnBucks authorization expiry, as Paynow sent it
    #[must_use]
    pub fn authorization_expires(&self) -> Option<&str> {
        self.authorization_expires.as_deref()
    }

    /// Deep link that opens this authorization in the InnBucks app.
    ///
    /// Paynow documents `com.innbucks.customer://purchase?paymentToken=<code>`.
    #[must_use]
    pub fn inn_bucks_deep_link(&self) -> Option<String> {
        self.authorization_code
            .as_ref()
            .map(|code| format!("{INNBUCKS_DEEP_LINK_PREFIX}{code}"))
    }

    /// O'mari OTP reference
    #[must_use]
    pub fn otp_reference(&self) -> Option<&str> {
        self.otp_reference.as_deref()
    }

    /// URL that accepts the O'mari OTP
    #[must_use]
    pub fn remote_otp_url(&self) -> Option<&Url> {
        self.remote_otp_url.as_ref()
    }
}

#[cfg(test)]
mod tests {
    use super::{Method, MethodArgs, Payment};
    use crate::{Client, Key};
    use rust_decimal::Decimal;
    use secrecy::SecretBox;
    use serde::Serialize;
    use url::Url;
    use uuid::Uuid;

    #[test]
    fn posted_values_match_the_hash() {
        let key = Uuid::parse_str("3e9fed89-60e1-4ce5-ab6e-6b1eb2d4f977").unwrap();
        let client = Client::new(1201, SecretBox::new(Box::new(Key::from(key))));
        let result = Url::parse("https://example.net/result").unwrap();
        let methods = [
            Method::eco_cash("0771111111"),
            Method::one_money("0772222222"),
            Method::inn_bucks(),
            Method::omari("0773333333"),
            Method::vmc("card-token"),
            Method::zimswitch("switch-token"),
        ];
        for method in methods {
            let payment = client.express_payment(
                method,
                "REF",
                Decimal::new(9999, 2),
                &result,
                "a@b.c",
                "trace",
            );

            #[derive(Serialize)]
            struct Msg<'a> {
                method: &'static str,
                #[serde(flatten)]
                payment: &'a Payment<'a>,
                hash: SecretBox<crate::Hash>,
            }
            let body = serde_urlencoded::to_string(&Msg {
                method: payment.method.name(),
                hash: client.hash(concat_express_payment!(
                    payment.method.name(),
                    payment,
                    MethodArgs::from(&payment.method)
                )),
                payment: &payment,
            })
            .unwrap();
            client.require_hash(&body).expect(&body);
        }
    }

    #[test]
    fn inn_bucks_deep_link_uses_the_authorization_code() {
        let body = "status=Ok&instructions=&paynowreference=42&pollurl=https%3A%2F%2Fexample.net%2Fpoll&authorizationcode=ABC123&authorizationexpires=13-Dec-2026+18%3A00&hash=unused";
        let response: super::Response = serde_urlencoded::from_str(body).unwrap();
        assert_eq!(response.instructions(), None);
        assert_eq!(response.authorization_code(), Some("ABC123"));
        assert_eq!(response.authorization_expires(), Some("13-Dec-2026 18:00"));
        assert_eq!(
            response.inn_bucks_deep_link().as_deref(),
            Some("com.innbucks.customer://purchase?paymentToken=ABC123")
        );
    }
}
