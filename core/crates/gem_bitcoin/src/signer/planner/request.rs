use primitives::{Asset, BitcoinChain, SignerError, SignerInput, UTXO};

#[derive(Debug, Clone)]
pub struct SpendRequest {
    pub chain: BitcoinChain,
    pub sender_address: String,
    pub destination_address: String,
    pub amount: u64,
    pub is_max: bool,
    pub memo: Option<Vec<u8>>,
    pub utxos: Vec<UTXO>,
}

impl SpendRequest {
    pub fn transfer(chain: BitcoinChain, input: &SignerInput) -> Result<Self, SignerError> {
        validate_native_chain_asset(chain, input.input_type.get_asset(), "unsupported Bitcoin asset transfer")?;

        Ok(Self {
            chain,
            sender_address: input.sender_address.clone(),
            destination_address: input.destination_address.clone(),
            amount: input.value_as_u64()?,
            is_max: input.is_max_value,
            memo: input.get_memo().map(|memo| memo.as_bytes().to_vec()),
            utxos: input.metadata.get_utxos()?,
        })
    }
}

fn validate_native_chain_asset(chain: BitcoinChain, asset: &Asset, message: &'static str) -> Result<(), SignerError> {
    (asset.id.chain == chain.get_chain() && asset.id.is_native()).then_some(()).ok_or_else(|| SignerError::invalid_input(message))
}
