use std::collections::HashSet;
use std::future::Future;
use std::str::FromStr;
use std::sync::{Arc, LazyLock, Mutex, OnceLock, PoisonError};
use std::time::{Duration, SystemTime};

use bitcoin::secp256k1::ecdsa::Signature;
use bitcoin::secp256k1::{Message, PublicKey, Secp256k1};
use primitives::time::unix_timestamp;
use spark_wallet::{
    DefaultSigner, HeaderProvider, InvoicePreimage, LightningSendAmounts, ListTransfersRequest, Network, Order, PagingFilter, PagingResult, SparkSignerAdapter, SparkWallet, SparkWalletConfig, TransferId, WalletBuilder, WalletTransfer,
};
use tokio::sync::Mutex as AsyncMutex;

use crate::address::SparkAddress;
use crate::error::LightningError;
use crate::invoice::{amount_to_send, decode_invoice};
use crate::keys::AccountKey;
use crate::mapper::map_transfer;
use crate::model::{LightningInvoice, LightningPayment, LightningPaymentStatus, LightningTransfer};
use crate::store::{LightningSend, LightningStore};

const SIGNATURE_LEN: usize = 65;
const COMPACT_SIGNATURE_LEN: usize = 64;
const PAYMENTS_LIMIT: u64 = 100;

static IN_FLIGHT: LazyLock<Mutex<HashSet<String>>> = LazyLock::new(Mutex::default);

pub struct LightningWallet {
    wallet: SparkWallet,
    store: Arc<dyn LightningStore>,
    loaded: OnceLock<()>,
    sending: AsyncMutex<()>,
    syncing: AsyncMutex<Result<(), LightningError>>,
}

enum SendState {
    Sent,
    Unsent,
}

struct InFlight(String);

impl InFlight {
    fn begin(transfer_id: &str) -> Self {
        IN_FLIGHT.lock().unwrap_or_else(PoisonError::into_inner).insert(transfer_id.to_string());
        Self(transfer_id.to_string())
    }

    fn contains(transfer_id: &str) -> bool {
        IN_FLIGHT.lock().unwrap_or_else(PoisonError::into_inner).contains(transfer_id)
    }
}

impl Drop for InFlight {
    fn drop(&mut self) {
        IN_FLIGHT.lock().unwrap_or_else(PoisonError::into_inner).remove(&self.0);
    }
}

impl LightningWallet {
    pub async fn open(account: AccountKey, store: Arc<dyn LightningStore>, partner: Arc<dyn HeaderProvider>) -> Result<Self, LightningError> {
        let signer = Arc::new(DefaultSigner::from_master(account.xpriv()));
        drop(account);
        let wallet = WalletBuilder::new(SparkWalletConfig::default_config(Network::Mainnet), Arc::new(SparkSignerAdapter::new(signer)))
            .with_so_extra_header_provider(partner.clone())
            .with_ssp_extra_header_provider(partner)
            .build()
            .await?;
        wallet.start_background_processing().await;
        Ok(Self {
            wallet,
            store,
            loaded: OnceLock::new(),
            sending: AsyncMutex::new(()),
            syncing: AsyncMutex::new(Ok(())),
        })
    }

    pub fn verify(&self, digest: &[u8; 32], signature: &[u8]) -> bool {
        verify_signature(&self.wallet.get_identity_public_key(), digest, signature)
    }

    pub fn address(&self) -> String {
        SparkAddress::new(self.wallet.get_identity_public_key().serialize()).encode()
    }

    pub async fn balance(&self) -> Result<u64, LightningError> {
        self.load().await?;
        Ok(self.wallet.get_balance().await?)
    }

    async fn load(&self) -> Result<(), LightningError> {
        if self.loaded.get().is_some() {
            return Ok(());
        }
        match self.sync().await {
            Err(error) if self.wallet.get_balance().await? == 0 => Err(error),
            Ok(()) | Err(_) => Ok(()),
        }
    }

    pub async fn create_invoice(&self) -> Result<String, LightningError> {
        Ok(self.wallet.create_lightning_invoice(0, None, InvoicePreimage::FromSigner, None, None, false).await?.invoice)
    }

    pub async fn send_fee(&self, invoice: &LightningInvoice, amount_sats: u64) -> Result<u64, LightningError> {
        Ok(self.wallet.fetch_lightning_send_fee_estimate(&invoice.invoice, amount_to_send(invoice, amount_sats, unix_timestamp())?).await?)
    }

    pub async fn send(&self, transfer: &LightningTransfer) -> Result<String, LightningError> {
        let _ = self.load().await;
        let invoice = decode_invoice(&transfer.invoice)?;
        let amount = amount_to_send(&invoice, transfer.amount_sats, unix_timestamp())?;
        let sending = self.sending.lock().await;
        if let Some(pending) = self.store.get_sends()?.into_iter().find(|send| send.invoice == invoice.invoice) {
            if let (Some(recorded), Some(requested)) = (pending.amount_sats, amount)
                && recorded != requested
            {
                return Err(LightningError::AmountMismatch { invoice: recorded, requested });
            }
            match self.resume(&pending).await {
                Ok(SendState::Unsent) => {}
                Ok(SendState::Sent) | Err(_) => return Ok(pending.transfer_id),
            }
        }
        amount_to_send(&invoice, transfer.amount_sats, unix_timestamp())?;
        let transfer_id = TransferId::generate();
        let id = transfer_id.to_string();
        let _in_flight = InFlight::begin(&id);
        self.store.add_send(LightningSend {
            transfer_id: id.clone(),
            invoice: invoice.invoice.clone(),
            amount_sats: amount,
        })?;
        drop(sending);
        let amounts = LightningSendAmounts {
            amount_sat: amount,
            max_fee_sat: Some(transfer.max_fee_sats),
        };
        match Box::pin(self.wallet.pay_lightning_invoice(&invoice.invoice, amounts, false, Some(transfer_id.clone()))).await {
            Ok(result) => Ok(result.transfer.id.to_string()),
            Err(error) => match self.payment(&transfer_id).await {
                Ok(None) => {
                    let _ = self.store.delete_send(&id);
                    Err(error.into())
                }
                Ok(Some(_)) | Err(_) => Ok(id),
            },
        }
    }

    pub async fn payments(&self) -> Result<Vec<LightningPayment>, LightningError> {
        Ok(self.transfers(latest_page()).await?.items.iter().filter_map(map_transfer).collect())
    }

    pub async fn payments_since(&self, timestamp: u64) -> Result<Vec<LightningPayment>, LightningError> {
        let since = SystemTime::UNIX_EPOCH + Duration::from_secs(timestamp);
        let transfers = collect_until(|page| self.transfers(page), |transfer| transfer.created_at.is_some_and(|created_at| created_at < since)).await?;
        Ok(transfers.iter().filter_map(map_transfer).collect())
    }

    async fn transfers(&self, page: PagingFilter) -> Result<PagingResult<WalletTransfer>, LightningError> {
        let request = ListTransfersRequest { paging: Some(page), transfer_ids: vec![] };
        Ok(self.wallet.list_transfers(request).await?)
    }

    pub async fn payment_status(&self, id: &str) -> Result<LightningPaymentStatus, LightningError> {
        let transfer_id = TransferId::from_str(id).map_err(|_| LightningError::InvalidTransfer)?;
        if let Some(payment) = self.payment(&transfer_id).await? {
            return Ok(payment.status);
        }
        let is_recorded = self.store.get_sends()?.iter().any(|send| send.transfer_id == id);
        Ok(if is_recorded { LightningPaymentStatus::Pending } else { LightningPaymentStatus::Failed })
    }

    async fn payment(&self, transfer_id: &TransferId) -> Result<Option<LightningPayment>, LightningError> {
        let request = ListTransfersRequest {
            paging: None,
            transfer_ids: vec![transfer_id.clone()],
        };
        let transfers = self.wallet.list_transfers(request).await?;
        Ok(transfers.items.iter().filter(|transfer| transfer.id == *transfer_id).find_map(map_transfer))
    }

    pub async fn sync(&self) -> Result<(), LightningError> {
        let Ok(mut syncing) = self.syncing.try_lock() else {
            return self.syncing.lock().await.clone();
        };
        *syncing = self.sync_wallet().await;
        syncing.clone()
    }

    async fn sync_wallet(&self) -> Result<(), LightningError> {
        let synced = self.wallet.sync().await.map_err(LightningError::from);
        match synced {
            Ok(()) => {
                let _ = self.loaded.set(());
            }
            Err(_) => {
                let _ = self.wallet.claim_pending_transfers().await;
            }
        }
        let resumed = self.resume_sends().await;
        synced.and(resumed)
    }

    async fn resume_sends(&self) -> Result<(), LightningError> {
        for send in self.store.get_sends()? {
            let _ = self.resume(&send).await;
        }
        Ok(())
    }

    async fn resume(&self, send: &LightningSend) -> Result<SendState, LightningError> {
        if InFlight::contains(&send.transfer_id) {
            return Ok(SendState::Sent);
        }
        if decode_invoice(&send.invoice)?.expires_at <= unix_timestamp() {
            self.store.delete_send(&send.transfer_id)?;
            return Ok(SendState::Unsent);
        }
        let transfer_id = TransferId::from_str(&send.transfer_id).map_err(|_| LightningError::InvalidTransfer)?;
        let state = match Box::pin(self.wallet.resume_lightning_send(&transfer_id, &send.invoice, send.amount_sats)).await? {
            Some(_) => SendState::Sent,
            None => match self.payment(&transfer_id).await?.map(|payment| payment.status) {
                Some(LightningPaymentStatus::Pending | LightningPaymentStatus::Completed) => SendState::Sent,
                Some(LightningPaymentStatus::Failed) | None => SendState::Unsent,
            },
        };
        match state {
            SendState::Sent => {}
            SendState::Unsent => self.store.delete_send(&send.transfer_id)?,
        }
        Ok(state)
    }
}

fn latest_page() -> PagingFilter {
    PagingFilter {
        offset: 0,
        limit: PAYMENTS_LIMIT,
        order: Order::Descending,
    }
}

async fn collect_until<T, Fut>(fetch: impl Fn(PagingFilter) -> Fut, is_known: impl Fn(&T) -> bool) -> Result<Vec<T>, LightningError>
where
    Fut: Future<Output = Result<PagingResult<T>, LightningError>>,
{
    let mut items = Vec::new();
    let mut next = Some(latest_page());
    while let Some(page) = next {
        let result = fetch(page).await?;
        next = result.next.filter(|_| !result.items.iter().any(&is_known));
        items.extend(result.items);
    }
    Ok(items)
}

fn verify_signature(public_key: &PublicKey, digest: &[u8; 32], signature: &[u8]) -> bool {
    if signature.len() != SIGNATURE_LEN {
        return false;
    }
    let Ok(signature) = Signature::from_compact(&signature[..COMPACT_SIGNATURE_LEN]) else {
        return false;
    };
    Secp256k1::verification_only().verify_ecdsa(&Message::from_digest(*digest), &signature, public_key).is_ok()
}

#[cfg(all(test, feature = "chain_integration_tests"))]
mod chain_integration_tests {
    use primitives::hex::decode_hex;

    use gem_client::testkit::MockClient;

    use super::*;
    use crate::keys::account_key;
    use crate::partner::PartnerHeaders;
    use crate::testkit::MemoryLightningStore;

    #[tokio::test]
    async fn test_lightning_wallet() {
        let store = Arc::new(MemoryLightningStore::default());
        let wallet = LightningWallet::open(
            account_key(&decode_hex("5eb00bbddcf069084889a8ab9155568165f5c453ccb85e70811aaed6f6da5fc19a5ac40b389cd370d086206dec8aa6c43daea6690f20ad3d8d48b2d2ce9e38e4").unwrap()).unwrap(),
            store,
            Arc::new(PartnerHeaders::new(MockClient::new())),
        )
        .await
        .unwrap();

        assert_eq!(wallet.wallet.get_identity_public_key().to_string(), "0281363910b0dc0015a4a25e758da30f0e28388ea5252c0e3713936f2d4ef7d3d5");
        wallet.sync().await.unwrap();
        wallet.balance().await.unwrap();
        wallet.payments().await.unwrap();
        assert_eq!(wallet.payment(&TransferId::generate()).await.unwrap(), None);
        assert_eq!(wallet.payment_status("transfer").await, Err(LightningError::InvalidTransfer));

        assert_eq!(decode_invoice(&wallet.create_invoice().await.unwrap()).unwrap().amount_sats, None);
    }
}

#[cfg(test)]
mod tests {
    use bitcoin::secp256k1::SecretKey;
    use signer::{SignatureScheme, Signer};

    use super::*;
    use crate::testkit::mock_page;

    #[tokio::test]
    async fn test_collect_until() {
        let fetch = |page| async move { Ok(mock_page(250, page)) };

        assert_eq!(collect_until(fetch, |_| false).await.unwrap(), (1..=250).rev().collect::<Vec<u64>>());
        assert_eq!(collect_until(fetch, |created_at| *created_at < 120).await.unwrap(), (51..=250).rev().collect::<Vec<u64>>());
        assert_eq!(collect_until(fetch, |created_at| *created_at < 240).await.unwrap(), (151..=250).rev().collect::<Vec<u64>>());
    }

    #[test]
    fn test_verify_signature() {
        let private_key = [7u8; 32];
        let public_key = PublicKey::from_secret_key(&Secp256k1::new(), &SecretKey::from_slice(&private_key).unwrap());
        let other_key = PublicKey::from_secret_key(&Secp256k1::new(), &SecretKey::from_slice(&[8u8; 32]).unwrap());
        let digest = [1u8; 32];
        let signature = Signer::sign_digest(SignatureScheme::Secp256k1, &digest, &private_key).unwrap();

        assert!(verify_signature(&public_key, &digest, &signature));
        assert!(!verify_signature(&other_key, &digest, &signature));
        assert!(!verify_signature(&public_key, &[2u8; 32], &signature));
        assert!(!verify_signature(&public_key, &digest, &signature[..COMPACT_SIGNATURE_LEN]));
        assert!(!verify_signature(&public_key, &digest, &[signature.as_slice(), &[0]].concat()));
    }
}
