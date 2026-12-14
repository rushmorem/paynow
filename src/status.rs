//! Status related messages

use crate::{Client, Hash};
use rust_decimal::Decimal;
use secrecy::SecretBox;
use serde::de::{self, Unexpected, Visitor};
use serde::{Deserialize, Serialize};
use std::fmt;
use time::format_description::BorrowedFormatItem;
use time::{Date, format_description};
use url::Url;

/// Paynow token expiry, for example `31-Dec-2027`.
const TOKEN_EXPIRY: &str = "[day padding:none]-[month repr:short]-[year]";

fn token_expiry_format() -> Vec<BorrowedFormatItem<'static>> {
    format_description::parse_borrowed::<1>(TOKEN_EXPIRY).expect("token expiry format")
}

mod token_expiry {
    use super::{Date, token_expiry_format};
    use serde::{Deserialize, Deserializer, Serializer, de};

    pub(super) fn deserialize<'de, D>(deserializer: D) -> Result<Date, D::Error>
    where
        D: Deserializer<'de>,
    {
        let value = String::deserialize(deserializer)?;
        Date::parse(&value, &token_expiry_format()).map_err(de::Error::custom)
    }

    pub(super) fn serialize<S>(date: &Date, serializer: S) -> Result<S::Ok, S::Error>
    where
        S: Serializer,
    {
        serializer.serialize_str(
            &date
                .format(&token_expiry_format())
                .map_err(serde::ser::Error::custom)?,
        )
    }
}

/// Whenever the status of a transaction is changed, for example payment made,
/// the Paynow server will send the following message to the merchant server.
/// The message will be sent as an HTTP POST to the resulturl specified by the
/// merchant when the transaction initiation occurred.
#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct Update {
    reference: String,
    #[serde(rename = "paynowreference")]
    paynow_reference: u64,
    amount: Decimal,
    status: Status,
    #[serde(rename = "pollurl")]
    poll_url: Url,
    #[serde(flatten)]
    token: Option<Token>,
    #[serde(flatten)]
    instrument: Instrument,
    hash: SecretBox<Hash>,
}

impl Update {
    /// Get a reference to the reference :)
    #[must_use]
    pub fn reference(&self) -> &str {
        &self.reference
    }

    /// Consume reference
    #[must_use]
    pub fn take_reference(self) -> String {
        self.reference
    }

    /// Get Paynow reference
    #[must_use]
    pub fn paynow_reference(&self) -> u64 {
        self.paynow_reference
    }

    /// Get amount
    #[must_use]
    pub fn amount(&self) -> Decimal {
        self.amount
    }

    /// Get status
    #[must_use]
    pub fn status(&self) -> Status {
        self.status
    }

    /// Get a reference to the poll URL
    #[must_use]
    pub fn poll_url(&self) -> &Url {
        &self.poll_url
    }

    /// Consume poll URL
    #[must_use]
    pub fn take_poll_url(self) -> Url {
        self.poll_url
    }

    /// Get a reference to the token
    #[must_use]
    pub fn token(&self) -> Option<&Token> {
        self.token.as_ref()
    }

    /// Consume the token
    #[must_use]
    pub fn take_token(self) -> Option<Token> {
        self.token
    }

    /// Payment instrument details, when Paynow included any
    #[must_use]
    pub fn instrument(&self) -> Option<&Instrument> {
        if self.instrument.is_empty() {
            None
        } else {
            Some(&self.instrument)
        }
    }

    /// Validate status update
    ///
    /// # Errors
    ///
    /// Returns an error if the hash is invalid
    #[allow(clippy::missing_panics_doc)]
    pub fn validate(&self, client: &Client) -> Result<(), crate::Error> {
        let format = token_expiry_format();
        client.validate_hash(
            &self.hash,
            format_args!(
                "{reference}{paynow_reference}{amount}{status}{poll_url}{token}{instrument}",
                reference = self.reference,
                paynow_reference = self.paynow_reference,
                amount = self.amount,
                status = self.status,
                poll_url = self.poll_url,
                token = match &self.token {
                    Some(x) => format!(
                        "{token}{expiry}",
                        token = x.token,
                        expiry = x.expiry.format(&format)?
                    ),
                    None => String::new(),
                },
                instrument = self.instrument.hash_values(),
            ),
        )
    }
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub(crate) struct MerchantTrace<'a> {
    pub(crate) id: u64,
    #[serde(rename = "merchanttrace")]
    pub(crate) merchant_trace: &'a str,
    pub(crate) status: Message,
    pub(crate) hash: SecretBox<Hash>,
}

/// The following fields will be returned in the status response message only if
/// the merchant has been permitted to tokenize payment instruments on Paynow.
/// Contact support@paynow.co.zw to apply for this functionality.
///
/// The token can be used to carry out recurring payments for customers of
/// merchants who have recurring payments enabled, without exposing the
/// customer’s sensitive payment instrument information to the merchant.
///
/// If `tokenize=true` is specified by the merchant in the initiate transaction
/// message, then a token of the payment instrument will be returned in the
/// Status Update message along with its expiry date.
///
/// Tokens are valid for up to six (6) months from the date of issue, dependent
/// upon the expiry date of the tokenized payment instrument.
#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct Token {
    token: String,
    #[serde(rename = "tokenexpiry", with = "token_expiry")]
    expiry: Date,
}

impl Token {
    /// Get a reference to the token
    #[must_use]
    pub fn token(&self) -> &str {
        &self.token
    }

    /// Consume token
    #[must_use]
    pub fn take_token(self) -> String {
        self.token
    }

    /// Get expiry date
    ///
    /// Paynow sends this as `D-MMM-YYYY`, for example `31-Dec-2027`.
    #[must_use]
    pub fn expiry(&self) -> Date {
        self.expiry
    }
}

/// Details of the instrument that paid, when Paynow is allowed to return them.
///
/// Present for successful payments on integrations set up to return instrument
/// details, and on passenger ticket transactions.
#[derive(Debug, Clone, Default, Serialize, Deserialize)]
pub struct Instrument {
    #[serde(rename = "paymentchannel")]
    channel: Option<String>,
    #[serde(rename = "paymentinstrument")]
    instrument: Option<String>,
    #[serde(rename = "paymentinstrumentname")]
    name: Option<String>,
    #[serde(rename = "paymentinstrumentnationality")]
    nationality: Option<String>,
    #[serde(rename = "paymentchannelreference")]
    reference: Option<String>,
    #[serde(rename = "paymentchanneleci")]
    electronic_commerce_indicator: Option<String>,
    #[serde(rename = "paymentfraudscore")]
    fraud_score: Option<String>,
    #[serde(rename = "paymentfrauddecision")]
    fraud_decision: Option<String>,
}

impl Instrument {
    fn is_empty(&self) -> bool {
        self.channel.is_none()
            && self.instrument.is_none()
            && self.name.is_none()
            && self.nationality.is_none()
            && self.reference.is_none()
            && self.electronic_commerce_indicator.is_none()
            && self.fraud_score.is_none()
            && self.fraud_decision.is_none()
    }

    fn hash_values(&self) -> String {
        [
            self.channel.as_deref(),
            self.instrument.as_deref(),
            self.name.as_deref(),
            self.nationality.as_deref(),
            self.reference.as_deref(),
            self.electronic_commerce_indicator.as_deref(),
            self.fraud_score.as_deref(),
            self.fraud_decision.as_deref(),
        ]
        .into_iter()
        .flatten()
        .collect()
    }

    /// Channel name, for example Visa, Mastercard, or Ecocash
    #[must_use]
    pub fn channel(&self) -> Option<&str> {
        self.channel.as_deref()
    }

    /// Masked card number or wallet number
    #[must_use]
    pub fn instrument(&self) -> Option<&str> {
        self.instrument.as_deref()
    }

    /// Cardholder name
    #[must_use]
    pub fn name(&self) -> Option<&str> {
        self.name.as_deref()
    }

    /// `Domestic` or `Foreign`
    #[must_use]
    pub fn nationality(&self) -> Option<&str> {
        self.nationality.as_deref()
    }

    /// Approval code from the payment channel
    #[must_use]
    pub fn reference(&self) -> Option<&str> {
        self.reference.as_deref()
    }

    /// Electronic Commerce Indicator
    #[must_use]
    pub fn electronic_commerce_indicator(&self) -> Option<&str> {
        self.electronic_commerce_indicator.as_deref()
    }

    /// Fraud score
    #[must_use]
    pub fn fraud_score(&self) -> Option<&str> {
        self.fraud_score.as_deref()
    }

    /// `Issue`, `Request Manual Review`, or `Reject`
    #[must_use]
    pub fn fraud_decision(&self) -> Option<&str> {
        self.fraud_decision.as_deref()
    }
}

/// Payment status
#[derive(Debug, Clone, Copy, Serialize, Deserialize)]
pub enum Status {
    /// Transaction has been created in Paynow, but has not yet been paid by
    /// the customer.
    Created,
    /// The transaction has been cancelled in Paynow and may not be resumed and
    /// needs to be recreated.
    Cancelled,
    /// Transaction has been created in Paynow and an up stream system, the
    /// customer has been referred to that upstream system but has not yet made
    /// payment.
    Sent,
    /// Transaction paid successfully, but is sitting in suspense waiting on
    /// the merchant to confirm delivery of the goods.
    #[serde(rename = "Awaiting Delivery")]
    AwaitingDelivery,
    /// The user or merchant has acknowledged delivery of the goods but the
    /// funds are still sitting in suspense awaiting the 24 hour confirmation
    /// window to close.
    Delivered,
    /// Transaction paid successfully, the merchant will receive the funds at
    /// next settlement.
    Paid,
    /// Transaction has been disputed by the Customer and funds are being held
    /// in suspense until the dispute has been resolved.
    Disputed,
    /// Funds were refunded back to the customer.
    Refunded,
}

impl fmt::Display for Status {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        write!(
            f,
            "{}",
            match self {
                Status::Paid => "Paid",
                Status::AwaitingDelivery => "Awaiting Delivery",
                Status::Delivered => "Delivered",
                Status::Created => "Created",
                Status::Sent => "Sent",
                Status::Cancelled => "Cancelled",
                Status::Disputed => "Disputed",
                Status::Refunded => "Refunded",
            }
        )
    }
}

macro_rules! status {
    ($name:ident) => {
        #[derive(Debug, Clone, Copy)]
        pub(crate) struct $name;

        impl serde::Serialize for $name {
            fn serialize<S>(&self, serializer: S) -> Result<S::Ok, S::Error>
            where
                S: serde::Serializer,
            {
                serializer.serialize_str(stringify!($name))
            }
        }

        impl<'de> serde::Deserialize<'de> for $name {
            fn deserialize<D>(deserializer: D) -> Result<Self, D::Error>
            where
                D: serde::Deserializer<'de>,
            {
                struct StatusVisitor;

                impl<'de> Visitor<'de> for StatusVisitor {
                    type Value = $name;

                    fn expecting(&self, formatter: &mut fmt::Formatter) -> fmt::Result {
                        write!(formatter, "the string {}", stringify!($name))
                    }

                    fn visit_str<E>(self, s: &str) -> Result<Self::Value, E>
                    where
                        E: de::Error,
                    {
                        if s == stringify!($name) {
                            Result::Ok($name)
                        } else {
                            Err(de::Error::invalid_value(Unexpected::Str(s), &self))
                        }
                    }
                }

                deserializer.deserialize_str(StatusVisitor)
            }
        }

        impl fmt::Display for $name {
            fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
                write!(f, stringify!($name))
            }
        }
    };
}

status!(Message);

status!(Error);

status!(Ok);

status!(NotFound);

#[cfg(test)]
mod tests {
    use super::{Update, token_expiry_format};
    use crate::{Client, Key};
    use secrecy::{ExposeSecret, SecretBox};
    use time::Date;
    use uuid::Uuid;

    #[test]
    fn token_expiry_uses_paynows_format() {
        let format = token_expiry_format();
        let date = Date::parse("31-Dec-2027", &format).unwrap();
        assert_eq!(date.format(&format).unwrap(), "31-Dec-2027");
        let date = Date::parse("3-Mar-2019", &format).unwrap();
        assert_eq!(date.format(&format).unwrap(), "3-Mar-2019");
    }

    #[test]
    fn status_update_keeps_token_and_instrument_in_the_hash() {
        let key = Uuid::parse_str("3e9fed89-60e1-4ce5-ab6e-6b1eb2d4f977").unwrap();
        let client = Client::new(1201, SecretBox::new(Box::new(Key::from(key))));
        let values = "REF951099.99Paidhttps://example.net/pollabc31-Dec-2027Visa";
        let hash = client.hash(format_args!("{values}"));
        let body = format!(
            "reference=REF&paynowreference=9510&amount=99.99&status=Paid&pollurl=https%3A%2F%2Fexample.net%2Fpoll&token=abc&tokenexpiry=31-Dec-2027&paymentchannel=Visa&hash={}",
            hash.expose_secret().0
        );
        let update: Update = serde_urlencoded::from_str(&body).unwrap();
        assert_eq!(update.token().unwrap().token(), "abc");
        assert_eq!(update.token().unwrap().expiry().to_string(), "2027-12-31");
        assert_eq!(update.instrument().unwrap().channel(), Some("Visa"));
        update.validate(&client).unwrap();
        client.require_hash(&body).unwrap();
    }

    #[test]
    fn status_update_without_a_token_still_parses() {
        let key = Uuid::parse_str("3e9fed89-60e1-4ce5-ab6e-6b1eb2d4f977").unwrap();
        let client = Client::new(1201, SecretBox::new(Box::new(Key::from(key))));
        let values = "REF951099.99Createdhttps://example.net/poll";
        let hash = client.hash(format_args!("{values}"));
        let body = format!(
            "reference=REF&paynowreference=9510&amount=99.99&status=Created&pollurl=https%3A%2F%2Fexample.net%2Fpoll&hash={}",
            hash.expose_secret().0
        );
        let update: Update = serde_urlencoded::from_str(&body).unwrap();
        assert!(update.token().is_none());
        assert!(update.instrument().is_none());
        update.validate(&client).unwrap();
        client.require_hash(&body).unwrap();
    }
}
