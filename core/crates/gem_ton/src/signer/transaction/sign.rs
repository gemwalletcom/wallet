use num_bigint::BigUint;
use primitives::{FeeOption, SignerError, SignerInput, TransactionLoadMetadata};

use super::{
    message::{InternalMessage, build_internal_message},
    request::{JettonTransferRequest, NftTransferRequest, TransferPayload, TransferRequest},
};
use crate::{address::Address, constants::NFT_TRANSFER_FORWARD_AMOUNT, models::TonConnectMessage, signer::signer::TonSigner, tvm::CellBuilder};

const MAX_WALLET_MESSAGES: usize = 4;
const STATE_INIT_EXPIRE_AT: u32 = u32::MAX;
const EXTERNAL_EXPIRE_WINDOW_SECS: u64 = 3600;

impl TonSigner {
    pub fn sign_transfer(&self, input: &SignerInput) -> Result<String, SignerError> {
        let request = TransferRequest::new_transfer(&input.destination_address, &input.value.to_string(), input.is_max_value, input.memo.clone())?;
        self.sign_requests(vec![request], &input.metadata, None)
    }

    pub fn sign_token_transfer(&self, input: &SignerInput) -> Result<String, SignerError> {
        let sender_token_address = input.metadata.get_sender_token_address()?.ok_or_else(|| SignerError::invalid_input("missing sender token address"))?;

        let jetton = JettonTransferRequest {
            query_id: 0,
            value: input.value.clone(),
            destination: Address::parse(&input.destination_address)?,
            response_address: Address::parse(&input.sender_address)?,
            custom_payload: None,
            forward_ton_amount: BigUint::from(1u8),
            comment: input.memo.clone(),
        };
        let request = TransferRequest::new_contract_transfer(&sender_token_address, optional_ton_attachment(input)?, TransferPayload::Jetton(jetton))?;
        self.sign_requests(vec![request], &input.metadata, None)
    }

    pub fn sign_nft_transfer(&self, input: &SignerInput) -> Result<String, SignerError> {
        let nft_asset = input.input_type.get_nft_asset()?;
        let nft_item = nft_asset.get_contract_address()?;
        let nft = NftTransferRequest {
            query_id: 0,
            new_owner: Address::parse(&input.destination_address)?,
            response_destination: Address::parse(&input.sender_address)?,
            forward_amount: BigUint::from(NFT_TRANSFER_FORWARD_AMOUNT),
            comment: input.memo.clone(),
        };
        let request = TransferRequest::new_contract_transfer(nft_item, optional_ton_attachment(input)?, TransferPayload::Nft(nft))?;
        self.sign_requests(vec![request], &input.metadata, None)
    }

    pub fn sign_swap(&self, input: &SignerInput) -> Result<Vec<String>, SignerError> {
        let swap_data = input.input_type.get_swap_data()?;
        let messages: Vec<TonConnectMessage> = serde_json::from_str(&swap_data.data.data).map_err(|error| SignerError::invalid_input(format!("invalid TON swap messages: {error}")))?;
        if messages.is_empty() || messages.len() > MAX_WALLET_MESSAGES {
            return SignerError::invalid_input_err("TON swap needs between one and four messages");
        }
        let requests = messages.into_iter().map(TonConnectMessage::into_request).collect::<Result<Vec<_>, _>>()?;
        Ok(vec![self.sign_requests(requests, &input.metadata, None)?])
    }

    pub(crate) fn sign_requests(&self, requests: Vec<TransferRequest>, metadata: &TransactionLoadMetadata, expire_at: Option<u32>) -> Result<String, SignerError> {
        let sequence = u32::try_from(metadata.get_sequence()?).map_err(|_| SignerError::invalid_input("TON sequence does not fit in u32"))?;
        let expire_at = expire_at_or_default(sequence, expire_at, metadata.get_block_timestamp()?)?;

        let internal_messages: Vec<InternalMessage> = requests.iter().map(build_internal_message).collect::<Result<_, _>>()?;
        let external_body = self.wallet().build_external_body(expire_at, sequence, &internal_messages)?;
        let signature = self.sign(&external_body.hash);
        let signed_body = CellBuilder::new().store_slice(&signature)?.store_cell(&external_body)?.end_cell()?;
        let signed_transaction = self.wallet().build_transaction(sequence == 0, signed_body)?;

        Ok(signed_transaction.to_boc_base64()?)
    }
}

fn optional_ton_attachment(input: &SignerInput) -> Result<BigUint, SignerError> {
    let Some(value) = input.fee.options.get(&FeeOption::TokenAccountCreation) else {
        return Ok(BigUint::ZERO);
    };
    value.to_biguint().ok_or_else(|| SignerError::invalid_input("invalid TON amount"))
}

fn expire_at_or_default(sequence: u32, expire_at: Option<u32>, block_timestamp: u64) -> Result<u32, SignerError> {
    match (sequence, expire_at) {
        (0, _) => Ok(STATE_INIT_EXPIRE_AT),
        (_, Some(value)) => Ok(value),
        (_, None) => u32::try_from(block_timestamp.saturating_add(EXTERNAL_EXPIRE_WINDOW_SECS)).map_err(|_| SignerError::invalid_input("TON expire time does not fit in u32")),
    }
}

#[cfg(test)]
mod tests {
    use num_bigint::{BigInt, BigUint};
    use primitives::hex;
    use primitives::{Address as AddressTrait, Asset, AssetId, AssetType, Chain, FeeOption, NFTAsset, SignerInput, TransactionFee, TransactionInputType, TransactionLoadMetadata, asset_constants::TON_USDT_TOKEN_ID, swap::SwapData};

    use super::super::{
        message::build_internal_message,
        request::{JettonTransferRequest, TransferPayload, TransferRequest},
    };
    use crate::{
        address::Address,
        constants::NFT_TRANSFER_ATTACHMENT,
        models::TonConnectMessage,
        signer::{
            TonSigner,
            testkit::{TEST_BLOCK_TIMESTAMP, mock_cell},
        },
        tvm::BagOfCells,
    };

    const TEST_TON_PRIVATE_KEY: &str = "c7702dadcd00d470df27dee0ddd97fbcf9deba52b60f7dd2b296ff42bb1fcad6";
    const TRUST_WALLET_PRIVATE_KEY: &str = "63474e5fe9511f1526a50567ce142befc343e71a49b865ac3908f58667319cb8";
    const SENDER_TOKEN_ADDRESS: &str = "EQAlgB03OjJKdXrlwZiGJD5snSzPKF2VL5bErJn_cqJANGH9";

    #[test]
    fn test_sign_transfer() {
        let signer = TonSigner::new(&hex::decode(TEST_TON_PRIVATE_KEY).unwrap()).unwrap();
        let address = signer.address().encode();

        let input = SignerInput::mock_with_input_type(
            TransactionInputType::Transfer { asset: Asset::from_chain(Chain::Ton) },
            &address,
            &address,
            "10000",
            TransactionLoadMetadata::mock_ton(1, TEST_BLOCK_TIMESTAMP),
        );
        assert_eq!(
            signer.sign_transfer(&input).unwrap(),
            "te6cckEBBAEArgABRYgBkF1w67cBLG0e0D7j0y2ShzflCe2JrlAjS4pC8UHg85AMAQGcOZ5W/jkCqNSj9wrP3isRN8k2PsJvAS1Rc7K+ABk/VgsvD4MSlcEFpS56SGhkmC7pSYwJM1Ocd7iIVUCY1DeFAimpoxc7msoAAAAAAQADAgFkQgBkF1w67cBLG0e0D7j0y2ShzflCe2JrlAjS4pC8UHg85BE4gAAAAAAAAAAAAAAAAAEDAABvNxKJ"
        );
    }

    #[test]
    fn test_sign_token_transfer() {
        let signer = TonSigner::new(&hex::decode(TEST_TON_PRIVATE_KEY).unwrap()).unwrap();
        let address = signer.address().encode();

        let asset = Asset::new(AssetId::from_token(Chain::Ton, TON_USDT_TOKEN_ID), String::new(), String::new(), 8, AssetType::TOKEN);
        let mut input = SignerInput::mock_with_input_type(
            TransactionInputType::Transfer { asset },
            &address,
            &address,
            "10000",
            TransactionLoadMetadata::mock_ton_jetton(1, TEST_BLOCK_TIMESTAMP, SENDER_TOKEN_ADDRESS),
        );
        input.fee = TransactionFee::new_from_fee_with_option(BigInt::from(0), FeeOption::TokenAccountCreation, BigInt::from(200_000_000), AssetId::from_chain(Chain::Ton));

        assert_eq!(
            signer.sign_token_transfer(&input).unwrap(),
            "te6cckECBAEAAQMAAUWIAZBdcOu3ASxtHtA+49Mtkoc35Qntia5QI0uKQvFB4POQDAEBnPWDEorxIDNizf9qxNR98qsBgzUW5tm/FnP5nzvnLn5ioh1Vh5i+KQFppwoZzAxJWVeFIjuUNZZAFYTjEpbwbQ8pqaMXO5rKAAAAAAEAAwIBaGIAEsAOm50ZJTq9cuDMQxIfNk6WZ5QuypfLYlZM/7lRIBogX14QAAAAAAAAAAAAAAAAAAEDAKYPin6lAAAAAAAAAAAicQgBkF1w67cBLG0e0D7j0y2ShzflCe2JrlAjS4pC8UHg85EAMguuHXbgJY2j2gfcemWyUOb8oT2xNcoEaXFIXig8HnICApt/D9g="
        );
    }

    #[test]
    fn test_sign_nft_transfer() {
        let signer = TonSigner::new(&hex::decode(TEST_TON_PRIVATE_KEY).unwrap()).unwrap();
        let mut input = SignerInput::mock_ton(
            TransactionInputType::TransferNft {
                asset: Asset::from_chain(Chain::Ton),
                nft_asset: NFTAsset::mock_ton(),
            },
            TransactionLoadMetadata::mock_ton(1, TEST_BLOCK_TIMESTAMP),
        );
        input.fee = TransactionFee::new_from_fee_with_option(BigInt::from(0), FeeOption::TokenAccountCreation, BigInt::from(NFT_TRANSFER_ATTACHMENT), AssetId::from_chain(Chain::Ton));

        assert_eq!(
            signer.sign_nft_transfer(&input).unwrap(),
            "te6cckECBAEAAQMAAUWIAZBdcOu3ASxtHtA+49Mtkoc35Qntia5QI0uKQvFB4POQDAEBnNqNNNoZtfnJIY5Ay3QVhWak/TIAnQoTWEq80qOayjpIrJzSwtwHEOKtIL9yqLZw0PhzzP5Q/hDKawfvX80AhAYpqaMXO5rKAAAAAAEAAwIBaGIAV+JOXDw3kOQ4ItjPbzx+NaNiiCQiiZ/HTTaiAwDgzHUgF9eEAAAAAAAAAAAAAAAAAAEDAKVfzD0UAAAAAAAAAACACxq4qfdwkRXv1VoZuOs5Ue3+8/kqqiDYJnNgb9gUgGjwAWNXFT7uEiK9+qtDNx1nKj2/3n8lVUQbBM5sDfsCkA0ccxLQCBmg7No="
        );
    }

    #[test]
    fn test_sign_nft_transfer_validates_contract_address() {
        let signer = TonSigner::new(&hex::decode(TEST_TON_PRIVATE_KEY).unwrap()).unwrap();

        let mut nft_asset = NFTAsset::mock_ton();
        nft_asset.contract_address = None;
        let input_type = TransactionInputType::TransferNft {
            asset: Asset::from_chain(Chain::Ton),
            nft_asset,
        };
        let input = SignerInput::mock_ton(input_type, TransactionLoadMetadata::mock_ton(1, TEST_BLOCK_TIMESTAMP));

        assert_eq!(signer.sign_nft_transfer(&input).unwrap_err().to_string(), "Invalid input: missing NFT contract address");
    }

    /// Deploy parity vector from TrustWallet wallet-core:
    /// https://github.com/trustwallet/wallet-core/blob/master/rust/tw_tests/tests/chains/ton/ton_sign.rs
    #[test]
    fn test_sign_wallet_deploy() {
        let private_key = hex::decode(TRUST_WALLET_PRIVATE_KEY).unwrap();
        let signer = TonSigner::new(&private_key).unwrap();
        let destination = Address::parse("EQDYW_1eScJVxtitoBRksvoV9cCYo4uKGWLVNIHB1JqRR3n0").unwrap();
        let request = TransferRequest {
            bounceable: true,
            ..TransferRequest::mock(destination)
        };
        assert_eq!(
            signer.sign_requests(vec![request], &TransactionLoadMetadata::mock_ton(0, TEST_BLOCK_TIMESTAMP), Some(1_671_135_440)).unwrap(),
            "te6cckECGgEAA7IAAkWIAM33x4uAd+uQTyXyCZPxflESlNVHpCeoOECtNsqVW9tmHgECAgE0AwQBnOfG8YGGhFeE+iDE1jxCYeWKElbGDm3oqm2pwAhmVWSzWv5n6vVq8JY0J6p4sL+hqJU3iYPH8TX5mGLfcbbmtwgpqaMX/////wAAAAAAAwUBFP8A9KQT9LzyyAsGAFEAAAAAKamjF/Qsd/kxvqIOxdAVBzEna7suKGCUdmEkWyMZ74Ez7o1BQAFiYgBsLf6vJOEq42xW0AoyWX0K+uBMUcXFDLFqmkDg6k1Io4hQAAAAAAAAAAAAAAAAAQcCASAICQAAAgFICgsE+PKDCNcYINMf0x/THwL4I7vyZO1E0NMf0x/T//QE0VFDuvKhUVG68qIF+QFUEGT5EPKj+AAkpMjLH1JAyx9SMMv/UhD0AMntVPgPAdMHIcAAn2xRkyDXSpbTB9QC+wDoMOAhwAHjACHAAuMAAcADkTDjDQOkyMsfEssfy/8MDQ4PAubQAdDTAyFxsJJfBOAi10nBIJJfBOAC0x8hghBwbHVnvSKCEGRzdHK9sJJfBeAD+kAwIPpEAcjKB8v/ydDtRNCBAUDXIfQEMFyBAQj0Cm+hMbOSXwfgBdM/yCWCEHBsdWe6kjgw4w0DghBkc3RyupJfBuMNEBECASASEwBu0gf6ANTUIvkABcjKBxXL/8nQd3SAGMjLBcsCIs8WUAX6AhTLaxLMzMlz+wDIQBSBAQj0UfKnAgBwgQEI1xj6ANM/yFQgR4EBCPRR8qeCEG5vdGVwdIAYyMsFywJQBs8WUAT6AhTLahLLH8s/yXP7AAIAbIEBCNcY+gDTPzBSJIEBCPRZ8qeCEGRzdHJwdIAYyMsFywJQBc8WUAP6AhPLassfEss/yXP7AAAK9ADJ7VQAeAH6APQEMPgnbyIwUAqhIb7y4FCCEHBsdWeDHrFwgBhQBMsFJs8WWPoCGfQAy2kXyx9SYMs/IMmAQPsABgCKUASBAQj0WTDtRNCBAUDXIMgBzxb0AMntVAFysI4jghBkc3Rygx6xcIAYUAXLBVADzxYj+gITy2rLH8s/yYBA+wCSXwPiAgEgFBUAWb0kK29qJoQICga5D6AhhHDUCAhHpJN9KZEM5pA+n/mDeBKAG3gQFImHFZ8xhAIBWBYXABG4yX7UTQ1wsfgAPbKd+1E0IEBQNch9AQwAsjKB8v/ydABgQEI9ApvoTGACASAYGQAZrc52omhAIGuQ64X/wAAZrx32omhAEGuQ64WPwJiaP4Q="
        );
    }

    fn swap_input(messages: &[TonConnectMessage]) -> SignerInput {
        let swap_data = SwapData {
            data: TonConnectMessage::swap_quote_data(messages).unwrap(),
            ..SwapData::mock_with_provider(primitives::SwapProvider::StonfiV2)
        };
        SignerInput::mock_ton(
            TransactionInputType::Swap {
                from_asset: Asset::from_chain(Chain::Ton),
                to_asset: Asset::from_chain(Chain::Ton),
                swap_data,
            },
            TransactionLoadMetadata::mock_ton(1, TEST_BLOCK_TIMESTAMP),
        )
    }

    fn swap_message(amount: u64) -> TonConnectMessage {
        TonConnectMessage::new(SENDER_TOKEN_ADDRESS.to_string(), &BigUint::from(amount), Some(mock_cell()))
    }

    #[test]
    fn test_sign_swap_uses_custom_payload_transfer() {
        let signer = TonSigner::new(&hex::decode(TEST_TON_PRIVATE_KEY).unwrap()).unwrap();

        let signed = signer.sign_swap(&swap_input(&[swap_message(241000000)])).unwrap();
        assert_eq!(
            signed,
            vec!["te6cckEBBAEAtAABRYgBkF1w67cBLG0e0D7j0y2ShzflCe2JrlAjS4pC8UHg85AMAQGcHQp8LxRiMxhkTkMWzybG81PKpbgn4g0nAUorAZT2vo69//gPgiZ4R7MkU7VZhit8MMLh0wo2sMB6FRXw+8iHASmpoxc7msoAAAAAAQADAgFoYgASwA6bnRklOr1y4MxDEh82TpZnlC7Kl8tiVkz/uVEgGiBy6vIAAAAAAAAAAAAAAAAAAQMACAAAAAAT4Cng".to_string()]
        );
    }

    #[test]
    fn test_sign_swap_signs_every_message() {
        let signer = TonSigner::new(&hex::decode(TEST_TON_PRIVATE_KEY).unwrap()).unwrap();
        let messages = (1..=5).map(swap_message).collect::<Vec<_>>();

        let signed = signer.sign_swap(&swap_input(&messages[..2])).unwrap();
        let body = BagOfCells::parse_base64_root(&signed[0]).unwrap().references[0].clone();

        assert_eq!(body.references.len(), 2);
        assert_eq!(signer.sign_swap(&swap_input(&messages)).unwrap_err().to_string(), "Invalid input: TON swap needs between one and four messages");
    }

    #[test]
    fn test_long_comments_use_snake_cells() {
        let address = Address::parse(SENDER_TOKEN_ADDRESS).unwrap();
        let comment = "memo".repeat(80);

        let transfer = TransferRequest {
            comment: Some(comment.clone()),
            ..TransferRequest::mock(address)
        };
        let native_payload = build_internal_message(&transfer).unwrap().message.references.first().unwrap().clone();
        assert!(!native_payload.references.is_empty());

        let jetton = TransferRequest {
            value: BigUint::ZERO,
            bounceable: true,
            payload: Some(TransferPayload::Jetton(JettonTransferRequest {
                comment: Some(comment),
                ..JettonTransferRequest::mock(address)
            })),
            ..TransferRequest::mock(address)
        };
        let jetton_payload = build_internal_message(&jetton).unwrap().message.references.first().unwrap().clone();
        assert_eq!(jetton_payload.references.len(), 1);
        assert!(!jetton_payload.references[0].references.is_empty());
    }
}
