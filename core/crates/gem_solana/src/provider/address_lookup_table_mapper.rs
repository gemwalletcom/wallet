use std::{error::Error, str::FromStr};

use crate::{AddressLookupTableAccount, Pubkey, models::AccountData};

pub(super) fn map_address_lookup_tables(addresses: &[String], accounts: Vec<Option<AccountData>>) -> Result<Vec<AddressLookupTableAccount>, Box<dyn Error + Send + Sync>> {
    accounts
        .into_iter()
        .enumerate()
        .filter_map(|(index, account)| account.map(|account| (index, account)))
        .map(|(index, account)| {
            let bytes = account.decoded_data()?;
            let address = Pubkey::from_str(&addresses[index])?;
            AddressLookupTableAccount::from_account_data(address, &bytes).map_err(|error| -> Box<dyn Error + Send + Sync> { format!("Invalid Solana address lookup table: {error}").into() })
        })
        .collect()
}

#[cfg(test)]
mod tests {
    use gem_encoding::encode_base64;

    use super::*;
    use crate::SolanaError;

    #[test]
    fn test_map_address_lookup_tables() {
        let table = Pubkey::new([9; 32]);
        let mut data = vec![0u8; 56];
        data[0..4].copy_from_slice(&1u32.to_le_bytes());
        data.extend_from_slice(&[2u8; 32]);
        let lookup_table = AccountData {
            data: vec![encode_base64(&data)],
            ..AccountData::mock()
        };
        let truncated = AccountData {
            data: vec![encode_base64(&data[..8])],
            ..AccountData::mock()
        };
        let addresses = vec![table.to_string(), Pubkey::new([8; 32]).to_string()];

        assert_eq!(
            map_address_lookup_tables(&addresses, vec![Some(lookup_table), None]).unwrap(),
            vec![AddressLookupTableAccount::new(table, vec![Pubkey::new([2u8; 32])])]
        );
        assert_eq!(
            map_address_lookup_tables(&addresses, vec![Some(truncated)]).unwrap_err().to_string(),
            format!("Invalid Solana address lookup table: {}", SolanaError::InvalidMessage)
        );
    }
}
