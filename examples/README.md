# Instructions

To run these examples you need to add the integration ID and key to your environment variables.

```bash
export PAYNOW_INTEGRATION_ID=YOUR_ID
export PAYNOW_INTEGRATION_KEY=YOUR_KEY
```

Replace `YOUR_ID` and `YOUR_KEY` with your *test* integration ID and key from Paynow respectively.

```bash
cargo run --example payment
cargo run --example poll_status
cargo run --example express_payment          # EcoCash
cargo run --example express_payment -- onemoney
cargo run --example innbucks
cargo run --example omari                    # then enter the SMS OTP
cargo run --example token_payment            # Visa/Mastercard, needs PAYNOW_TOKEN
cargo run --example token_payment -- zimswitch
```

`PAYNOW_TOKEN` is a card token from an earlier payment started with `tokenize = true`. Phone numbers in the examples are placeholders; change them before charging a wallet.
