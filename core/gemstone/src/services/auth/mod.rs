pub mod rules;
#[cfg(test)]
mod testkit;

use std::sync::Arc;

use gem_auth::is_auth_supported;
use primitives::{Account, AuthMessage, AuthNonce, AuthPayload, Chain, Wallet};

use crate::api::{GemApiError, GemDeviceApiClient};
use crate::keystore::decode_password;
use crate::keystore::{GemKeystore, keystore_id_for_wallet};
use crate::services::device::GemDeviceKeyService;
use crate::services::error::{GemServiceError, required_account};
use crate::services::wallet::GemKeystorePassword;

#[derive(uniffi::Object)]
pub struct GemAuthService {
    api: Arc<GemDeviceApiClient>,
    keystore: Arc<GemKeystore>,
    password: Arc<dyn GemKeystorePassword>,
    device_key: Arc<GemDeviceKeyService>,
}

#[uniffi::export]
impl GemAuthService {
    #[uniffi::constructor]
    pub fn new(api: Arc<GemDeviceApiClient>, keystore: Arc<GemKeystore>, password: Arc<dyn GemKeystorePassword>, device_key: Arc<GemDeviceKeyService>) -> Self {
        Self { api, keystore, password, device_key }
    }
}

impl GemAuthService {
    pub async fn get_nonce(&self) -> Result<AuthNonce, GemServiceError> {
        Ok(self.api.client.get_auth_nonce().await.map_err(GemApiError::from)?)
    }

    pub async fn get_auth_payload(&self, wallet: Wallet) -> Result<AuthPayload, GemServiceError> {
        let account = required_account(&wallet, rules::AUTH_CHAIN)?;
        let nonce = self.get_nonce().await?.nonce;
        let signature = self.sign(&wallet, &account, nonce.clone())?;
        Ok(AuthPayload {
            device_id: self.device_key.device_id()?,
            chain: account.chain,
            address: account.address,
            nonce,
            signature,
        })
    }

    pub fn get_signature(&self, wallet: &Wallet, chain: Chain, nonce: String) -> Result<Option<String>, GemServiceError> {
        if !is_auth_supported(chain) {
            return Ok(None);
        }
        let account = required_account(wallet, chain)?;
        Ok(Some(self.sign(wallet, &account, nonce)?))
    }

    fn sign(&self, wallet: &Wallet, account: &Account, nonce: String) -> Result<String, GemServiceError> {
        let message = AuthMessage {
            chain: account.chain,
            address: account.address.clone(),
            auth_nonce: nonce,
        };
        let password = decode_password(&self.password.get_password(false)?);
        Ok(self.keystore.sign_auth(keystore_id_for_wallet(wallet.id.id()), account, &message, password)?)
    }
}

#[cfg(test)]
mod tests {
    use futures::executor::block_on;
    use gem_auth::verify_auth_signature;

    use super::*;
    use crate::services::wallet::testkit::{PHRASE, WalletTestkit};
    use crate::testkit::TestAlienProvider;

    #[test]
    fn test_get_signature() {
        let chains = vec![Chain::Ethereum, Chain::HyperCore, Chain::Solana, Chain::Bitcoin];
        let wallets = WalletTestkit::new();
        let wallet = block_on(wallets.import_chains("Auth", PHRASE, chains.clone()));
        let service = GemAuthService::mock(Arc::new(GemDeviceApiClient::mock(Arc::new(TestAlienProvider::offline()))), &wallets);
        wallets.passwords.create_requests.lock().unwrap().clear();

        for chain in chains {
            let message = AuthMessage {
                chain,
                address: wallet.account(chain).unwrap().address.clone(),
                auth_nonce: "quote-1".to_string(),
            };
            let signature = service.get_signature(&wallet, chain, message.auth_nonce.clone()).unwrap();

            assert_eq!(signature.is_some_and(|signature| verify_auth_signature(&message, &signature)), is_auth_supported(chain), "{chain}");
        }
        assert_eq!(*wallets.passwords.create_requests.lock().unwrap(), vec![false; 3], "a chain without a scheme never reads the password");
    }
}
