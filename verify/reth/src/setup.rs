use alloy_evm::EvmEnv;
use reth_bsc::evm::block_env::BscBlockEnv;
use reth_bsc::evm::transaction::BscTxEnv;
use reth_bsc::hardforks::bsc::BscHardfork;
use revm::bytecode::Bytecode;
use revm::context::{BlockEnv, CfgEnv, TxEnv};
use revm::database::InMemoryDB;
use revm::primitives::{B256, Bytes, TxKind, U256};
use revm::state::AccountInfo;
use runner::{Fork, Message, Run, State};

use crate::convert::{to_address, to_u256, word_to_u256};

/// The block every judge runs in: coinbase zero, no base fee, `0x44` zero, the run's gas as
/// the block's gas limit.
pub fn environment(run: &Run) -> EvmEnv<BscHardfork, BscBlockEnv> {
    let mut cfg = CfgEnv::new_with_spec(hardfork(run.fork)).with_chain_id(run.chain);
    cfg.tx_gas_limit_cap = Some(u64::MAX);
    cfg.disable_block_gas_limit = true;
    let mut block = BlockEnv {
        number: U256::from(run.block),
        timestamp: U256::from(run.time),
        gas_limit: run.gas,
        basefee: 0,
        difficulty: U256::ZERO,
        prevrandao: Some(B256::ZERO),
        ..BlockEnv::default()
    };
    if let Some(blob) = block.blob_excess_gas_and_price.as_mut() {
        blob.blob_gasprice = 0;
    }
    EvmEnv::new(cfg, BscBlockEnv::new(block, 0))
}

fn hardfork(fork: Fork) -> BscHardfork {
    match fork {
        Fork::Jenner => BscHardfork::Jenner,
        Fork::Hooke => BscHardfork::Hooke,
    }
}

/// A transaction whose frame starts with exactly the run's gas: revm subtracts the intrinsic
/// gas from the limit before the first frame opens.
pub fn transaction(run: &Run, pre: &State, cfg: &CfgEnv<BscHardfork>) -> Result<BscTxEnv, String> {
    let creates = run.op == Message::Create;
    let intrinsic = cfg.gas_params.initial_tx_gas(&run.input, creates, 0, 0, 0, None).initial_regular_gas;
    let gas_limit = run.gas.checked_add(intrinsic).ok_or("gas overflows")?;
    let kind = if creates { TxKind::Create } else { TxKind::Call(to_address(run.target)) };
    let nonce = pre.get(&run.sender).map_or(0, |sender| sender.nonce);
    TxEnv::builder()
        .caller(to_address(run.sender))
        .kind(kind)
        .value(to_u256(run.wei))
        .data(Bytes::from(run.input.clone()))
        .gas_limit(gas_limit)
        .gas_price(0)
        .nonce(nonce)
        .chain_id(Some(run.chain))
        .build()
        .map(BscTxEnv::new)
        .map_err(|error| format!("{error:?}"))
}

pub fn database(pre: &State) -> Result<InMemoryDB, String> {
    let mut db = InMemoryDB::default();
    for (address, account) in pre {
        let code = Bytecode::new_raw_checked(Bytes::from(account.code.clone()))
            .map_err(|error| format!("code of {}: {error:?}", address.to_hex()))?;
        let mut info = AccountInfo::from_bytecode(code);
        info.balance = to_u256(account.wei);
        info.nonce = account.nonce;
        db.insert_account_info(to_address(*address), info);
        for (key, word) in &account.slots {
            db.insert_account_storage(to_address(*address), word_to_u256(*key), word_to_u256(*word))
                .map_err(|error| format!("{error:?}"))?;
        }
    }
    Ok(db)
}
