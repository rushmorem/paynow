//! Payment messages

#[macro_use]
mod macros {
    #[doc(hidden)]
    #[macro_export]
    macro_rules! concat_payment {
        ($payment:expr) => {
            format_args!("{id}{reference}{amount}{additional_info}{return_url}{result_url}{auth_email}{auth_phone}{auth_name}{tokenize}{merchant_trace}{status}",
                         id=$payment.id,
                         reference=$payment.reference,
                         amount=$payment.amount,
                         additional_info=$payment.additional_info.unwrap_or(""),
                         return_url=$payment.return_url.map(|x| x.to_string()).unwrap_or(String::new()),
                         result_url=$payment.result_url,
                         auth_email=$payment.auth_email.unwrap_or(""),
                         auth_phone=$payment.auth_phone.unwrap_or(""),
                         auth_name=$payment.auth_name.unwrap_or(""),
                         tokenize=$payment.tokenize.map(|x| x.to_string()).unwrap_or(String::new()),
                         merchant_trace=$payment.merchant_trace.unwrap_or(""),
                         status=$payment.status,
                         )
        }
    }
}

pub mod express;

use crate::{Client, Error, Hash, Payload, status};
use error::Error as PaymentError;
use rust_decimal::Decimal;
use secrecy::SecretBox;
use serde::{Deserialize, Serialize};
use std::future::Future;
use url::Url;

/// Payment
#[derive(Debug, Clone, Serialize)]
pub struct Payment<'a> {
    pub(crate) id: u64,
    pub(crate) reference: &'a str,
    pub(crate) amount: Decimal,
    #[serde(rename = "additionalinfo")]
    pub(crate) additional_info: Option<&'a str>,
    #[serde(rename = "returnurl")]
    pub(crate) return_url: Option<&'a Url>,
    #[serde(rename = "resulturl")]
    pub(crate) result_url: &'a Url,
    #[serde(rename = "authemail")]
    pub(crate) auth_email: Option<&'a str>,
    #[serde(rename = "authphone")]
    pub(crate) auth_phone: Option<&'a str>,
    #[serde(rename = "authname")]
    pub(crate) auth_name: Option<&'a str>,
    pub(crate) tokenize: Option<bool>,
    #[serde(rename = "merchanttrace")]
    pub(crate) merchant_trace: Option<&'a str>,
    pub(crate) status: status::Message,
}

impl<'a> Payment<'a> {
    /// Set additional info
    pub fn additional_info(&mut self, info: &'a str) -> &mut Self {
        self.additional_info = Some(info);
        self
    }

    /// Set auth email
    ///
    /// Required for express checkout. Paynow uses it to sign the customer in
    /// for the payment session.
    pub fn auth_email(&mut self, email: &'a str) -> &mut Self {
        self.auth_email = Some(email);
        self
    }

    /// Set the customer's mobile number for this payment session
    pub fn auth_phone(&mut self, phone: &'a str) -> &mut Self {
        self.auth_phone = Some(phone);
        self
    }

    /// Set the customer's name for this payment session
    pub fn auth_name(&mut self, name: &'a str) -> &mut Self {
        self.auth_name = Some(name);
        self
    }

    /// Set merchant trace
    pub fn merchant_trace(&mut self, id: &'a str) -> &mut Self {
        self.merchant_trace = Some(id);
        self
    }

    /// Ask Paynow to return a reusable card token
    ///
    /// Applies when the customer pays with Visa, Mastercard, or Zimswitch.
    /// Paynow must have enabled tokenization for the integration.
    pub fn tokenize(&mut self, tokenize: bool) -> &mut Self {
        self.tokenize = Some(tokenize);
        self
    }
}

/// Message that can be submitted to Paynow
pub trait Submit {
    type Response;

    /// Submits the message to Paynow
    fn submit(self, client: &Client) -> impl Future<Output = Result<Self::Response, Error>> + Send;
}

impl Submit for &'_ Payment<'_> {
    type Response = Response;

    async fn submit(self, client: &Client) -> Result<Self::Response, Error> {
        #[derive(Debug, Clone, Serialize)]
        struct Msg<'a> {
            #[serde(flatten)]
            payment: &'a Payment<'a>,
            hash: SecretBox<Hash>,
        }
        let endpoint = client
            .base
            .join("initiatetransaction")
            .map_err(Error::InvalidPaymentUrl)?;
        let payload = Msg {
            hash: client.hash(concat_payment!(self)),
            payment: self,
        };
        let res: Response = client
            .submit(endpoint, Payload::Form(&payload))
            .await
            .map_err(|err| match err {
                Error::UnexpectedResponse(error, msg) => {
                    match serde_urlencoded::from_str::<'_, error::Response>(&msg) {
                        Ok(res) => match PaymentError::from(res) {
                            PaymentError::InvalidId => Error::InvalidId(client.id),
                            PaymentError::AmountOverflow => Error::AmountOverflow(self.amount),
                            PaymentError::InvalidAmount => Error::InvalidAmount(self.amount),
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
    #[serde(rename = "browserurl")]
    browser_url: Url,
    #[serde(rename = "pollurl")]
    poll_url: Url,
    /// Present on some successful initiate responses. Included in the hash
    /// when Paynow sends it.
    #[serde(default, rename = "paynowreference")]
    paynow_reference: Option<u64>,
    hash: SecretBox<Hash>,
}

impl Response {
    /// Get a reference to the browser URL
    #[must_use]
    pub fn browser_url(&self) -> &Url {
        &self.browser_url
    }

    /// Consume browser URL
    #[must_use]
    pub fn take_browser_url(self) -> Url {
        self.browser_url
    }

    /// Get reference to poll URL
    #[must_use]
    pub fn poll_url(&self) -> &Url {
        &self.poll_url
    }

    /// Consume poll URL
    #[must_use]
    pub fn take_poll_url(self) -> Url {
        self.poll_url
    }

    /// Paynow reference, when the initiate response includes one
    #[must_use]
    pub fn paynow_reference(&self) -> Option<u64> {
        self.paynow_reference
    }
}

pub(crate) mod error {
    use crate::status;
    use serde::Deserialize;

    #[derive(Debug, Clone, Deserialize)]
    pub(crate) enum Error {
        InvalidId,
        InvalidAmount,
        AmountOverflow,
        InsufficientBalance,
        Response(String),
    }

    #[derive(Debug, Clone, Deserialize)]
    pub(crate) struct Response {
        #[allow(dead_code)]
        pub(crate) status: status::Error,
        pub(crate) error: String,
    }

    impl From<Response> for Error {
        fn from(res: Response) -> Self {
            match res.error.as_str() {
                "Invalid Id." => Self::InvalidId,
                "Invalid amount field." => Self::InvalidAmount,
                "Conversion overflows." => Self::AmountOverflow,
                "Insufficient balance" => Self::InsufficientBalance,
                _ => Self::Response(res.error),
            }
        }
    }
}

#[cfg(test)]
mod tests {
    use super::Payment;
    use crate::{Client, Key};
    use rust_decimal::Decimal;
    use secrecy::{ExposeSecret, SecretBox};
    use serde::Serialize;
    use url::Url;
    use uuid::Uuid;

    #[test]
    fn initiate_fields_hash_to_the_documented_value() {
        let key = Uuid::parse_str("3e9fed89-60e1-4ce5-ab6e-6b1eb2d4f977").unwrap();
        let client = Client::new(1201, SecretBox::new(Box::new(Key::from(key))));
        let return_url = Url::parse("http://www.google.com/search?q=returnurl").unwrap();
        let result_url = Url::parse("http://www.google.com/search?q=resulturl").unwrap();
        let mut payment =
            client.payment("TEST REF", Decimal::new(9999, 2), &return_url, &result_url);
        payment.additional_info("A test ticket transaction");

        let hash = client.hash(concat_payment!(payment));
        assert_eq!(
            hash.expose_secret().0,
            "2A033FC38798D913D42ECB786B9B19645ADEDBDE788862032F1BD82CF3B92DEF84F316385D5B40DBB35F1A4FD7D5BFE73835174136463CDD48C9366B0749C689"
        );

        #[derive(Serialize)]
        struct Msg<'a> {
            #[serde(flatten)]
            payment: &'a Payment<'a>,
            hash: SecretBox<crate::Hash>,
        }
        let body = serde_urlencoded::to_string(&Msg {
            payment: &payment,
            hash: hash.clone(),
        })
        .unwrap();
        client.require_hash(&body).unwrap();
    }
}
