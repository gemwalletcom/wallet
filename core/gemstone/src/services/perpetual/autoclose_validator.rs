use primitives::{PerpetualDirection, PriceChangeCalculator, TpslType};

#[derive(Debug, Clone, Copy, PartialEq, Eq, uniffi::Enum)]
pub enum AutocloseValidation {
    Valid,
    InvalidAmount,
    TriggerMustBeHigher,
    TriggerMustBeLower,
}

#[derive(Debug)]
pub struct AutocloseValidator {
    trigger_type: TpslType,
    direction: PerpetualDirection,
    market_price: f64,
}

impl AutocloseValidator {
    pub fn new(trigger_type: TpslType, direction: PerpetualDirection, market_price: f64) -> Self {
        Self { trigger_type, direction, market_price }
    }

    pub fn validate_optional(&self, price: Option<f64>) -> AutocloseValidation {
        price.map_or(AutocloseValidation::Valid, |price| self.validate(price))
    }

    pub fn validate(&self, price: f64) -> AutocloseValidation {
        if price <= 0.0 {
            return AutocloseValidation::InvalidAmount;
        }
        let must_be_above = match self.trigger_type {
            TpslType::TakeProfit => self.direction == PerpetualDirection::Long,
            TpslType::StopLoss => self.direction == PerpetualDirection::Short,
        };
        if must_be_above {
            if price > self.market_price { AutocloseValidation::Valid } else { AutocloseValidation::TriggerMustBeHigher }
        } else if price < self.market_price {
            AutocloseValidation::Valid
        } else {
            AutocloseValidation::TriggerMustBeLower
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn test_invalid_amount() {
        let validator = AutocloseValidator::new(TpslType::TakeProfit, PerpetualDirection::Long, 100.0);
        assert_eq!(validator.validate(0.0), AutocloseValidation::InvalidAmount);
        assert_eq!(validator.validate(-1.0), AutocloseValidation::InvalidAmount);
    }

    #[test]
    fn test_long_take_profit_must_be_above_market() {
        let validator = AutocloseValidator::new(TpslType::TakeProfit, PerpetualDirection::Long, 100.0);
        assert_eq!(validator.validate(110.0), AutocloseValidation::Valid);
        assert_eq!(validator.validate(90.0), AutocloseValidation::TriggerMustBeHigher);
        assert_eq!(validator.validate(100.0), AutocloseValidation::TriggerMustBeHigher);
    }

    #[test]
    fn test_long_stop_loss_must_be_below_market() {
        let validator = AutocloseValidator::new(TpslType::StopLoss, PerpetualDirection::Long, 100.0);
        assert_eq!(validator.validate(90.0), AutocloseValidation::Valid);
        assert_eq!(validator.validate(110.0), AutocloseValidation::TriggerMustBeLower);
        assert_eq!(validator.validate(100.0), AutocloseValidation::TriggerMustBeLower);
    }

    #[test]
    fn test_short_take_profit_must_be_below_market() {
        let validator = AutocloseValidator::new(TpslType::TakeProfit, PerpetualDirection::Short, 100.0);
        assert_eq!(validator.validate(90.0), AutocloseValidation::Valid);
        assert_eq!(validator.validate(110.0), AutocloseValidation::TriggerMustBeLower);
    }

    #[test]
    fn test_short_stop_loss_must_be_above_market() {
        let validator = AutocloseValidator::new(TpslType::StopLoss, PerpetualDirection::Short, 100.0);
        assert_eq!(validator.validate(110.0), AutocloseValidation::Valid);
        assert_eq!(validator.validate(90.0), AutocloseValidation::TriggerMustBeHigher);
    }
}

#[derive(Debug, Clone)]
pub struct AutocloseEstimator {
    pub entry_price: f64,
    pub position_size: f64,
    pub direction: PerpetualDirection,
    pub leverage: u8,
}

impl AutocloseEstimator {
    pub fn new(entry_price: f64, position_size: f64, direction: PerpetualDirection, leverage: u8) -> Self {
        Self {
            entry_price,
            position_size,
            direction,
            leverage,
        }
    }

    pub fn for_open(market_price: f64, size: f64, leverage: u8, direction: PerpetualDirection) -> Self {
        let position_size = if market_price > 0.0 { size * f64::from(leverage) / market_price } else { 0.0 };
        Self::new(market_price, position_size, direction, leverage)
    }

    pub fn percent_suggestions(&self) -> Vec<u8> {
        crate::config::perpetual_config::get_autoclose_suggestions(self.leverage)
    }

    pub fn has_size(&self) -> bool {
        self.position_size != 0.0
    }

    pub fn pnl(&self, price: f64) -> f64 {
        let side = match self.direction {
            PerpetualDirection::Long => 1.0,
            PerpetualDirection::Short => -1.0,
        };
        side * (price - self.entry_price) * self.position_size.abs()
    }

    pub fn price_change_percent(&self, price: f64) -> f64 {
        let raw = PriceChangeCalculator::percentage(self.entry_price, price);
        match self.direction {
            PerpetualDirection::Short => -raw,
            PerpetualDirection::Long => raw,
        }
    }

    pub fn roe(&self, price: f64) -> f64 {
        self.price_change_percent(price) * f64::from(self.leverage)
    }

    pub fn is_profit(&self, price: Option<f64>, tpsl_type: TpslType) -> bool {
        match price {
            Some(price) => self.roe(price) >= 0.0,
            None => tpsl_type == TpslType::TakeProfit,
        }
    }

    pub fn target_price_from_roe(&self, roe_percent: i32, trigger_type: TpslType) -> f64 {
        let leverage = f64::from(self.leverage.max(1));
        let fraction = f64::from(roe_percent) / leverage / 100.0;
        let sign = match (&self.direction, trigger_type) {
            (PerpetualDirection::Long, TpslType::TakeProfit) | (PerpetualDirection::Short, TpslType::StopLoss) => 1.0,
            (PerpetualDirection::Long, TpslType::StopLoss) | (PerpetualDirection::Short, TpslType::TakeProfit) => -1.0,
        };
        (self.entry_price * (1.0 + sign * fraction)).max(0.0)
    }
}

#[cfg(test)]
mod estimator_tests {
    use super::*;

    #[test]
    fn test_has_size_counts_a_short_position_held_as_a_negative_size() {
        assert!(AutocloseEstimator::new(100.0, 1.0, PerpetualDirection::Long, 2).has_size());
        assert!(AutocloseEstimator::new(100.0, -1.0, PerpetualDirection::Short, 2).has_size());
        assert!(!AutocloseEstimator::new(100.0, 0.0, PerpetualDirection::Long, 2).has_size());
    }

    #[test]
    fn test_pnl_follows_the_direction_and_ignores_the_size_sign() {
        assert_eq!(AutocloseEstimator::new(100.0, 2.0, PerpetualDirection::Long, 1).pnl(110.0), 20.0);
        assert_eq!(AutocloseEstimator::new(100.0, -2.0, PerpetualDirection::Short, 1).pnl(110.0), -20.0);
        assert_eq!(AutocloseEstimator::new(100.0, -2.0, PerpetualDirection::Short, 1).pnl(90.0), 20.0);
    }

    #[test]
    fn test_target_price_from_roe_survives_a_zero_leverage() {
        assert!((AutocloseEstimator::new(100.0, 1.0, PerpetualDirection::Long, 2).target_price_from_roe(20, TpslType::TakeProfit) - 110.0).abs() < 1e-9);
        assert!((AutocloseEstimator::new(100.0, 1.0, PerpetualDirection::Long, 2).target_price_from_roe(20, TpslType::StopLoss) - 90.0).abs() < 1e-9);
        assert!(AutocloseEstimator::new(100.0, 1.0, PerpetualDirection::Long, 0).target_price_from_roe(20, TpslType::TakeProfit).is_finite());
    }

    #[test]
    fn test_target_price_from_roe_stops_at_zero() {
        let short = AutocloseEstimator::new(100.0, -1.0, PerpetualDirection::Short, 1);
        assert_eq!(short.target_price_from_roe(100, TpslType::TakeProfit), 0.0);
        assert_eq!(short.target_price_from_roe(200, TpslType::TakeProfit), 0.0);
        assert_eq!(short.target_price_from_roe(50, TpslType::TakeProfit), 50.0);
    }

    #[test]
    fn test_a_target_price_reads_as_profit_from_its_return_and_falls_back_to_the_trigger_kind() {
        let estimator = AutocloseEstimator::new(100.0, 1.0, PerpetualDirection::Long, 5);

        assert!(estimator.is_profit(Some(110.0), TpslType::StopLoss));
        assert!(!estimator.is_profit(Some(90.0), TpslType::TakeProfit));
        assert!(estimator.is_profit(None, TpslType::TakeProfit));
        assert!(!estimator.is_profit(None, TpslType::StopLoss));
    }
}
