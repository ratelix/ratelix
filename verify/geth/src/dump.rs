use runner::{Account, Address, Amount, State, Word};
use serde_json::Value;

use crate::hex::{prefixed_bytes, unprefixed_bytes};

/// The state `evm run --dump` prints once the run is over.
pub fn parse_dump(text: &str) -> Result<State, String> {
    let value: Value = serde_json::from_str(text).map_err(|error| format!("the dump: {error}"))?;
    let accounts = value
        .get("accounts")
        .and_then(Value::as_object)
        .ok_or("the dump has no accounts")?;
    accounts
        .iter()
        .map(|(key, account)| -> Result<(Address, Account), String> {
            Ok((address(key)?, parse_account(account)?))
        })
        .collect()
}

/// Geth names an account by its checksummed address, or by its hash when it lost the address.
fn address(key: &str) -> Result<Address, String> {
    Address::parse(&key.to_ascii_lowercase()).map_err(|error| format!("the dump names {key}: {error}"))
}

fn parse_account(value: &Value) -> Result<Account, String> {
    let object = value.as_object().ok_or("an account is not an object")?;
    let balance = object.get("balance").and_then(Value::as_str).ok_or("an account without a balance")?;
    let mut account = Account {
        wei: Amount::parse(balance).map_err(|error| error.to_string())?,
        nonce: object.get("nonce").and_then(Value::as_u64).ok_or("an account without a nonce")?,
        code: match object.get("code").and_then(Value::as_str) {
            Some(code) => prefixed_bytes(code)?,
            None => Vec::new(),
        },
        ..Account::default()
    };
    if let Some(storage) = object.get("storage").and_then(Value::as_object) {
        for (key, word) in storage {
            account.set_slot(slot_key(key)?, slot_word(word)?);
        }
    }
    Ok(account)
}

fn slot_key(key: &str) -> Result<Word, String> {
    Word::parse(&key.to_ascii_lowercase()).map_err(|error| error.to_string())
}

/// A slot's value without `0x` and without its leading zero bytes.
fn slot_word(value: &Value) -> Result<Word, String> {
    let text = value.as_str().ok_or("a slot's value is not a string")?;
    Word::from_low_bytes(&unprefixed_bytes(text)?).ok_or_else(|| format!("slot value {text} is wider than a word"))
}

#[cfg(test)]
mod tests {
    use super::*;

    const DUMP: &str = r#"{
    "root": "0x0000000000000000000000000000000000000000000000000000000000000000",
    "accounts": {
        "0x000000000000000000000000000000000000c0DE": {
            "balance": "0",
            "nonce": 1,
            "root": "0x00",
            "codeHash": "0x00",
            "code": "0x6080604052348015600e575f5ffd5b50",
            "storage": {
                "0x1f4c1e6b1d3b2f0a9e8c7d6b5a4938271605f4e3d2c1b0a99887766554433221": "03de",
                "0x7a2d4e9c0b1f3e5d7c9a8b6f4e2d0c1b3a5f7e9d8c6b4a2f0e1d3c5b7a9f8e6d": "0a"
            },
            "address": "0x000000000000000000000000000000000000c0de",
            "key": "0x00"
        },
        "0x00000000000000000000000000000000000A11cE": {
            "balance": "1000000000000000000",
            "nonce": 0,
            "root": "0x00",
            "codeHash": "0x00"
        }
    }
}"#;

    #[test]
    fn reads_accounts_and_slots() {
        let state = parse_dump(DUMP).unwrap();
        let token = &state[&Address::parse("0x000000000000000000000000000000000000c0de").unwrap()];
        assert_eq!(token.nonce, 1);
        assert_eq!(token.code.len(), 17);
        let words: Vec<String> = token.slots.values().map(Word::to_hex).collect();
        assert_eq!(
            words,
            [
                "0x00000000000000000000000000000000000000000000000000000000000003de",
                "0x000000000000000000000000000000000000000000000000000000000000000a",
            ]
        );
        let sender = &state[&Address::parse("0x00000000000000000000000000000000000a11ce").unwrap()];
        assert_eq!(sender.wei.to_decimal(), "1000000000000000000");
        assert!(sender.code.is_empty());
    }

    #[test]
    fn refuses_an_account_known_only_by_its_hash() {
        let text = r#"{"root":"0x","accounts":{"pre(0x1234)":{"balance":"0","nonce":0,"root":"0x","codeHash":"0x"}}}"#;
        assert!(parse_dump(text).is_err());
    }
}
