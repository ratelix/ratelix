use runner::{Address, Fork, Run, State, Word, encode_hex};
use serde_json::{Map, Value, json};

/// Every fork up to the run's one from block or time zero. BSC enables Jenner and Hooke only
/// under Parlia, and Geth refuses a Hooke time that is not after Jenner's.
const BLOCK_FORKS: [&str; 24] = [
    "homesteadBlock",
    "eip150Block",
    "eip155Block",
    "eip158Block",
    "byzantiumBlock",
    "constantinopleBlock",
    "petersburgBlock",
    "istanbulBlock",
    "muirGlacierBlock",
    "ramanujanBlock",
    "nielsBlock",
    "mirrorSyncBlock",
    "brunoBlock",
    "eulerBlock",
    "gibbsBlock",
    "nanoBlock",
    "moranBlock",
    "planckBlock",
    "lubanBlock",
    "platoBlock",
    "berlinBlock",
    "londonBlock",
    "hertzBlock",
    "hertzfixBlock",
];
const TIME_FORKS: [&str; 17] = [
    "shanghaiTime",
    "keplerTime",
    "feynmanTime",
    "feynmanFixTime",
    "cancunTime",
    "haberTime",
    "haberFixTime",
    "bohrTime",
    "pascalTime",
    "pragueTime",
    "lorentzTime",
    "maxwellTime",
    "fermiTime",
    "osakaTime",
    "mendelTime",
    "pasteurTime",
    "jennerTime",
];
const HOOKE_TIME: u64 = 1;
const BLOB_FORKS: [&str; 3] = ["cancun", "prague", "osaka"];
const BLOB_TARGET: u64 = 3;
const BLOB_MAX: u64 = 6;
const BLOB_UPDATE_FRACTION: u64 = 3_338_477;

/// A genesis whose block is the run's block and whose accounts are the pre-state.
pub fn genesis(run: &Run, pre: &State) -> Value {
    json!({
        "config": config(run),
        "nonce": "0",
        "timestamp": run.time.to_string(),
        "extraData": "0x",
        "gasLimit": run.gas.to_string(),
        "difficulty": "0",
        "mixHash": Word::ZERO.to_hex(),
        "coinbase": Address::ZERO.to_hex(),
        "number": run.block.to_string(),
        "gasUsed": "0",
        "parentHash": Word::ZERO.to_hex(),
        "baseFeePerGas": "0",
        "alloc": alloc(pre),
    })
}

fn config(run: &Run) -> Value {
    let mut config = Map::new();
    config.insert("chainId".to_owned(), json!(run.chain));
    for fork in BLOCK_FORKS.iter().chain(&TIME_FORKS) {
        config.insert((*fork).to_owned(), json!(0));
    }
    if run.fork == Fork::Hooke {
        config.insert("hookeTime".to_owned(), json!(HOOKE_TIME));
    }
    config.insert("parlia".to_owned(), json!({}));
    let blob = json!({"target": BLOB_TARGET, "max": BLOB_MAX, "baseFeeUpdateFraction": BLOB_UPDATE_FRACTION});
    let schedule: Map<String, Value> =
        BLOB_FORKS.iter().map(|fork| ((*fork).to_owned(), blob.clone())).collect();
    config.insert("blobSchedule".to_owned(), Value::Object(schedule));
    Value::Object(config)
}

fn alloc(pre: &State) -> Value {
    let accounts: Map<String, Value> = pre
        .iter()
        .map(|(address, account)| {
            let storage: Map<String, Value> =
                account.slots.iter().map(|(key, word)| (key.to_hex(), json!(word.to_hex()))).collect();
            let entry = json!({
                "balance": account.wei.to_decimal(),
                "nonce": account.nonce.to_string(),
                "code": encode_hex(&account.code),
                "storage": storage,
            });
            (address.to_hex(), entry)
        })
        .collect();
    Value::Object(accounts)
}

#[cfg(test)]
mod tests {
    use super::*;
    use runner::{Account, Amount, Message};

    fn run(fork: Fork) -> Run {
        Run {
            fork,
            chain: 97,
            block: 7,
            time: 1_800_000_000,
            sender: Address([0xa1; 20]),
            op: Message::Call,
            target: Address([0xc0; 20]),
            wei: Amount::ZERO,
            input: Vec::new(),
            gas: 100_000,
        }
    }

    #[test]
    fn hooke_starts_one_second_after_jenner() {
        let hooke = genesis(&run(Fork::Hooke), &State::new());
        assert_eq!(hooke["config"]["jennerTime"], json!(0));
        assert_eq!(hooke["config"]["hookeTime"], json!(1));
        let jenner = genesis(&run(Fork::Jenner), &State::new());
        assert!(jenner["config"].get("hookeTime").is_none());
        assert_eq!(jenner["config"]["parlia"], json!({}));
    }

    #[test]
    fn the_block_is_the_runs() {
        let value = genesis(&run(Fork::Hooke), &State::new());
        assert_eq!(value["gasLimit"], json!("100000"));
        assert_eq!(value["number"], json!("7"));
        assert_eq!(value["timestamp"], json!("1800000000"));
        assert_eq!(value["baseFeePerGas"], json!("0"));
        assert_eq!(value["config"]["chainId"], json!(97));
    }

    #[test]
    fn the_accounts_are_the_pre_state() {
        let mut account = Account { wei: Amount::from(5), nonce: 2, code: vec![0x00], ..Account::default() };
        account.set_slot(Word::ZERO, Word([1; 32]));
        let pre = State::from([(Address([0xc0; 20]), account)]);
        let value = genesis(&run(Fork::Jenner), &pre);
        let entry = &value["alloc"]["0xc0c0c0c0c0c0c0c0c0c0c0c0c0c0c0c0c0c0c0c0"];
        assert_eq!(entry["balance"], json!("5"));
        assert_eq!(entry["nonce"], json!("2"));
        assert_eq!(entry["code"], json!("0x00"));
        assert_eq!(entry["storage"][Word::ZERO.to_hex()], json!(Word([1; 32]).to_hex()));
    }
}
