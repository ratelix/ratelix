use revm::primitives::{self, B256, U256};
use runner::{Address, Amount, Word};

pub fn to_address(address: Address) -> primitives::Address {
    primitives::Address::from(address.0)
}

pub fn from_address(address: primitives::Address) -> Address {
    Address(address.into_array())
}

pub fn to_u256(amount: Amount) -> U256 {
    U256::from_be_bytes(amount.0)
}

pub fn amount(value: U256) -> Amount {
    Amount(value.to_be_bytes())
}

pub fn word(value: U256) -> Word {
    Word(value.to_be_bytes())
}

pub fn word_to_u256(word: Word) -> U256 {
    U256::from_be_bytes(word.0)
}

pub fn topic(value: B256) -> Word {
    Word(value.0)
}
