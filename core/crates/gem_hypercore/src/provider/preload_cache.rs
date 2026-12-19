use crate::config::HypercoreConfig;
use crate::models::referral::Referral;
use crate::models::spot::SpotMeta;
use crate::models::token::SpotToken;
use crate::models::user::{AgentApproval, AgentSession, UserAbstractionMode, UserFee};
use primitives::unix_seconds;
use primitives::{Preferences, PreferencesExt, UnifiedAccountSwitch};
use std::error::Error;
use std::future::Future;
use std::sync::Arc;

#[derive(Clone, Copy)]
pub(crate) struct UserFeeRates {
    pub(crate) perpetual_cross: f64,
    pub(crate) spot_cross: f64,
}

impl UserFeeRates {
    fn discounted(user_fees: &UserFee, discount: f64) -> Self {
        let discount = 1.0 - discount;
        Self {
            perpetual_cross: user_fees.user_cross_rate * discount,
            spot_cross: user_fees.user_spot_cross_rate * discount,
        }
    }
}

pub(crate) struct UserFeeRateOptions {
    current: UserFeeRates,
    referral: UserFeeRates,
}

impl UserFeeRateOptions {
    pub(crate) fn current(&self) -> UserFeeRates {
        self.current
    }
}

pub(crate) struct HyperCoreCache {
    preferences: Arc<dyn Preferences>,
    config: HypercoreConfig,
}

impl HyperCoreCache {
    const AGENT_NAME_PREFIX: &'static str = "gemwallet_";
    const MAX_NAMED_AGENT_SESSIONS: usize = 3;
    const REFERRAL_APPROVED_KEY: &'static str = "referral_approved";
    const BUILDER_FEE_APPROVED_KEY: &'static str = "builder_fee_approved";
    const UNIFIED_ACCOUNT_KEY: &'static str = "unified_account";
    const AGENT_VALID_UNTIL_KEY: &'static str = "agent_valid_until";
    const USER_PERPETUAL_FEE_RATE_KEY: &'static str = "user_perpetual_fee_rate";
    const USER_SPOT_FEE_RATE_KEY: &'static str = "user_spot_fee_rate";
    const USER_REFERRAL_PERPETUAL_FEE_RATE_KEY: &'static str = "user_referral_perpetual_fee_rate";
    const USER_REFERRAL_SPOT_FEE_RATE_KEY: &'static str = "user_referral_spot_fee_rate";
    const SPOT_TOKEN_KEY: &'static str = "spot_token";
    const USER_FEES_TTL: u64 = 86_400 * 7;
    const USER_FEE_RATE_SCALE: f64 = 1_000_000_000.0;

    pub(crate) fn new(preferences: Arc<dyn Preferences>, config: HypercoreConfig) -> Self {
        Self { preferences, config }
    }

    fn cache_key(&self, address: &str, key: &str) -> String {
        format!("{}_{}", address, key)
    }

    fn spot_token_key(index: i32) -> String {
        format!("{}_{}", Self::SPOT_TOKEN_KEY, index)
    }

    fn current_time() -> Result<i64, Box<dyn Error + Send + Sync>> {
        Ok(unix_seconds()? as i64)
    }

    fn agent_name(agent_address: &str) -> String {
        format!("{}{}", Self::AGENT_NAME_PREFIX, &agent_address[agent_address.len().saturating_sub(6)..])
    }

    fn agent_name_for_approval(agents: &[AgentSession], agent_address: &str) -> String {
        if agents.iter().filter(|agent| !agent.name.is_empty()).count() < Self::MAX_NAMED_AGENT_SESSIONS {
            return Self::agent_name(agent_address);
        }

        agents
            .iter()
            .filter(|agent| !agent.name.is_empty())
            .min_by_key(|agent| agent.valid_until)
            .map(|agent| agent.name.clone())
            .unwrap_or_else(|| Self::agent_name(agent_address))
    }

    pub(crate) async fn needs_referral_approval<F>(&self, address: &str, checker: F) -> Result<bool, Box<dyn Error + Send + Sync>>
    where
        F: Future<Output = Result<Referral, Box<dyn Error + Send + Sync>>>,
    {
        let cache_key = self.cache_key(address, Self::REFERRAL_APPROVED_KEY);

        if let Some(true) = self.preferences.get_bool(&cache_key)? {
            return Ok(false);
        }

        let referral = checker.await?;
        let needs_approval = referral.referred_by.is_none() && referral.cum_vlm < 10000.0;

        if !needs_approval {
            self.preferences.set_bool(&cache_key, true)?;
        }

        Ok(needs_approval)
    }

    pub(crate) async fn needs_builder_fee_approval<F>(&self, address: &str, checker: F) -> Result<bool, Box<dyn Error + Send + Sync>>
    where
        F: Future<Output = Result<u32, Box<dyn Error + Send + Sync>>>,
    {
        let cache_key = self.cache_key(address, Self::BUILDER_FEE_APPROVED_KEY);

        if let Some(true) = self.preferences.get_bool(&cache_key)? {
            return Ok(false);
        }

        let fee = checker.await?;
        let needs_approval = self.config.max_builder_fee_bps > fee;

        if !needs_approval {
            self.preferences.set_bool(&cache_key, true)?;
        }

        Ok(needs_approval)
    }

    pub(crate) async fn needs_unified_account_switch<F>(&self, address: &str, checker: F) -> Result<Option<UnifiedAccountSwitch>, Box<dyn Error + Send + Sync>>
    where
        F: Future<Output = Result<UserAbstractionMode, Box<dyn Error + Send + Sync>>>,
    {
        let cache_key = self.cache_key(address, Self::UNIFIED_ACCOUNT_KEY);

        if let Some(true) = self.preferences.get_bool(&cache_key)? {
            return Ok(None);
        }

        let switch = checker.await?.unified_account_switch();

        if switch.is_none() {
            self.preferences.set_bool(&cache_key, true)?;
        }

        Ok(switch)
    }

    fn get_cached_fee_rates(&self, address: &str, perpetual_key: &str, spot_key: &str) -> Result<Option<UserFeeRates>, Box<dyn Error + Send + Sync>> {
        let perpetual_cache_key = self.cache_key(address, perpetual_key);
        let spot_cache_key = self.cache_key(address, spot_key);
        let (Some(perpetual_cross), Some(spot_cross)) = (
            self.preferences.get_i64_with_ttl(&perpetual_cache_key, Self::USER_FEES_TTL)?,
            self.preferences.get_i64_with_ttl(&spot_cache_key, Self::USER_FEES_TTL)?,
        ) else {
            return Ok(None);
        };
        Ok(Some(UserFeeRates {
            perpetual_cross: perpetual_cross as f64 / Self::USER_FEE_RATE_SCALE,
            spot_cross: spot_cross as f64 / Self::USER_FEE_RATE_SCALE,
        }))
    }

    fn set_cached_fee_rates(&self, address: &str, perpetual_key: &str, spot_key: &str, fee_rates: UserFeeRates) -> Result<(), Box<dyn Error + Send + Sync>> {
        let perpetual_cache_key = self.cache_key(address, perpetual_key);
        let spot_cache_key = self.cache_key(address, spot_key);
        self.preferences
            .set_i64_with_ttl(&perpetual_cache_key, (fee_rates.perpetual_cross * Self::USER_FEE_RATE_SCALE).round() as i64, Self::USER_FEES_TTL)?;
        self.preferences.set_i64_with_ttl(&spot_cache_key, (fee_rates.spot_cross * Self::USER_FEE_RATE_SCALE).round() as i64, Self::USER_FEES_TTL)
    }

    pub(crate) async fn get_user_fee_rates<F>(&self, address: &str, request: F) -> Result<UserFeeRateOptions, Box<dyn Error + Send + Sync>>
    where
        F: Future<Output = Result<UserFee, Box<dyn Error + Send + Sync>>>,
    {
        if let (Some(current), Some(referral)) = (
            self.get_cached_fee_rates(address, Self::USER_PERPETUAL_FEE_RATE_KEY, Self::USER_SPOT_FEE_RATE_KEY)?,
            self.get_cached_fee_rates(address, Self::USER_REFERRAL_PERPETUAL_FEE_RATE_KEY, Self::USER_REFERRAL_SPOT_FEE_RATE_KEY)?,
        ) {
            return Ok(UserFeeRateOptions { current, referral });
        }

        let user_fees = request.await?;
        let current = UserFeeRates::discounted(&user_fees, user_fees.active_referral_discount);
        let referral = UserFeeRates::discounted(&user_fees, user_fees.fee_schedule.referral_discount);
        self.set_cached_fee_rates(address, Self::USER_PERPETUAL_FEE_RATE_KEY, Self::USER_SPOT_FEE_RATE_KEY, current)?;
        self.set_cached_fee_rates(address, Self::USER_REFERRAL_PERPETUAL_FEE_RATE_KEY, Self::USER_REFERRAL_SPOT_FEE_RATE_KEY, referral)?;
        Ok(UserFeeRateOptions { current, referral })
    }

    fn get_spot_token(&self, index: i32) -> Result<Option<SpotToken>, Box<dyn Error + Send + Sync>> {
        Ok(self.preferences.get(Self::spot_token_key(index))?.and_then(|value| serde_json::from_str(&value).ok()))
    }

    pub(crate) async fn get_spot_tokens<F>(&self, indexes: &[i32], request: F) -> Result<Vec<SpotToken>, Box<dyn Error + Send + Sync>>
    where
        F: Future<Output = Result<SpotMeta, Box<dyn Error + Send + Sync>>>,
    {
        let hits: Vec<Option<SpotToken>> = indexes.iter().map(|index| self.get_spot_token(*index)).collect::<Result<_, _>>()?;
        if let Some(tokens) = hits.iter().cloned().collect::<Option<Vec<_>>>() {
            return Ok(tokens);
        }

        let tokens: Vec<SpotToken> = request.await?.tokens.into_iter().filter(|token| indexes.contains(&token.index)).collect();
        for token in tokens.iter().filter(|token| hits.iter().flatten().all(|hit| hit.index != token.index)) {
            self.preferences.set(Self::spot_token_key(token.index), serde_json::to_string(token)?)?;
        }
        Ok(tokens)
    }

    pub(crate) fn activate_referral_fee_rates(&self, address: &str, fee_rates: &UserFeeRateOptions) -> Result<UserFeeRates, Box<dyn Error + Send + Sync>> {
        self.set_cached_fee_rates(address, Self::USER_PERPETUAL_FEE_RATE_KEY, Self::USER_SPOT_FEE_RATE_KEY, fee_rates.referral)?;
        Ok(fee_rates.referral)
    }

    pub(crate) async fn manage_agent<F>(&self, sender_address: &str, secure_preferences: Arc<dyn primitives::Preferences>, get_agents: F) -> Result<AgentApproval, Box<dyn Error + Send + Sync>>
    where
        F: Future<Output = Result<Vec<AgentSession>, Box<dyn Error + Send + Sync>>>,
    {
        let agent = crate::agent::Agent::new(secure_preferences);
        let (agent_address, agent_private_key) = agent.get_or_create_credentials(sender_address)?;
        let agent_name = Self::agent_name(&agent_address);
        let cache_key = self.cache_key(&agent_address, Self::AGENT_VALID_UNTIL_KEY);
        let current_time = Self::current_time()?;

        if let Some(cached_valid_until) = self.preferences.get_i64(&cache_key)?
            && current_time < cached_valid_until
        {
            return Ok(AgentApproval {
                approval_required: false,
                name: agent_name,
                address: agent_address,
                private_key: agent_private_key,
            });
        }

        let agents = get_agents.await?;

        if let Some(api_agent) = agents.iter().find(|agent| agent.address.eq_ignore_ascii_case(&agent_address)) {
            let valid_until = (api_agent.valid_until / 1000) as i64;
            self.preferences.set_i64(&cache_key, valid_until)?;

            if current_time >= valid_until {
                let (new_address, new_key) = agent.regenerate_credentials(sender_address)?;
                Ok(AgentApproval {
                    approval_required: true,
                    name: api_agent.name.clone(),
                    address: new_address,
                    private_key: new_key,
                })
            } else {
                Ok(AgentApproval {
                    approval_required: false,
                    name: api_agent.name.clone(),
                    address: agent_address,
                    private_key: agent_private_key,
                })
            }
        } else {
            let agent_name = Self::agent_name_for_approval(&agents, &agent_address);
            Ok(AgentApproval {
                approval_required: true,
                name: agent_name,
                address: agent_address,
                private_key: agent_private_key,
            })
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::models::user::UserFeeSchedule;
    use primitives::InMemoryPreferences;

    #[tokio::test]
    async fn test_activate_referral_fee_rates() {
        let cache = HyperCoreCache::mock();
        let user_fees = UserFee {
            user_cross_rate: 0.00045,
            user_spot_cross_rate: 0.0007,
            active_referral_discount: 0.0,
            fee_schedule: UserFeeSchedule { referral_discount: 0.04 },
        };

        let fee_rates = cache.get_user_fee_rates("0xsender", async { Ok(user_fees) }).await.unwrap();
        let referral_fee_rates = cache.activate_referral_fee_rates("0xsender", &fee_rates).unwrap();

        assert_eq!(referral_fee_rates.perpetual_cross, 0.000432);
        assert_eq!(referral_fee_rates.spot_cross, 0.000672);

        let cached_fee_rates = cache.get_user_fee_rates("0xsender", async { Err::<UserFee, Box<dyn Error + Send + Sync>>("must use cached fee rates".into()) }).await.unwrap();
        assert_eq!(cached_fee_rates.current().perpetual_cross, 0.000432);
        assert_eq!(cached_fee_rates.current().spot_cross, 0.000672);
    }

    #[tokio::test]
    async fn test_needs_unified_account_switch_until_the_account_is_unified() {
        let cache = HyperCoreCache::mock();
        let mode = |mode: UserAbstractionMode| async move { Ok::<_, Box<dyn Error + Send + Sync>>(mode) };

        assert_eq!(cache.needs_unified_account_switch("0xsender", mode(UserAbstractionMode::Default)).await.unwrap(), Some(UnifiedAccountSwitch::Agent));
        assert_eq!(cache.needs_unified_account_switch("0xsender", mode(UserAbstractionMode::Disabled)).await.unwrap(), Some(UnifiedAccountSwitch::Agent));
        assert_eq!(cache.needs_unified_account_switch("0xsender", mode(UserAbstractionMode::DexAbstraction)).await.unwrap(), Some(UnifiedAccountSwitch::User));
        assert_eq!(cache.needs_unified_account_switch("0xsender", mode(UserAbstractionMode::PortfolioMargin)).await.unwrap(), None);

        let cached = cache
            .needs_unified_account_switch("0xsender", async { Err::<UserAbstractionMode, Box<dyn Error + Send + Sync>>("must use the cached mode".into()) })
            .await;
        assert_eq!(cached.unwrap(), None, "a unified account is never asked again, even if it later switches back");
    }

    #[tokio::test]
    async fn test_manage_agent_replaces_oldest_named_session_at_limit() {
        let cache = HyperCoreCache::mock();
        let secure_preferences = Arc::new(InMemoryPreferences::new());
        let agents = vec![
            AgentSession::mock("", "0x0000000000000000000000000000000000000000", 500),
            AgentSession::mock("newest", "0x1111111111111111111111111111111111111111", 3_000),
            AgentSession::mock("oldest", "0x2222222222222222222222222222222222222222", 1_000),
            AgentSession::mock("middle", "0x3333333333333333333333333333333333333333", 2_000),
        ];

        let approval = cache.manage_agent("0xsender", secure_preferences, async { Ok(agents) }).await.unwrap();

        assert!(approval.approval_required);
        assert_eq!(approval.name, "oldest");
    }

    #[tokio::test]
    async fn test_manage_agent_uses_new_agent_name_below_limit() {
        let cache = HyperCoreCache::mock();
        let secure_preferences = Arc::new(InMemoryPreferences::new());
        let agents = vec![
            AgentSession::mock("newest", "0x1111111111111111111111111111111111111111", 3_000),
            AgentSession::mock("oldest", "0x2222222222222222222222222222222222222222", 1_000),
            AgentSession::mock("", "0x0000000000000000000000000000000000000000", 500),
        ];

        let approval = cache.manage_agent("0xsender", secure_preferences, async { Ok(agents) }).await.unwrap();

        assert!(approval.approval_required);
        assert_eq!(approval.name, HyperCoreCache::agent_name(&approval.address));
    }
}
