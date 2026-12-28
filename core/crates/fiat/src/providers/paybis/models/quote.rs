use serde::{Deserialize, Serialize};

#[derive(Serialize, Debug)]
#[serde(rename_all = "camelCase")]
pub struct QuoteRequest {
    pub amount: String,
    pub direction_change: String,
    pub is_received_amount: bool,
    pub currency_code_from: String,
    pub currency_code_to: String,
}

#[derive(Debug, Clone, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct PaybisQuote {
    pub id: String,
    #[serde(default)]
    pub payment_methods: Vec<PaymentMethod>,
    #[serde(default)]
    pub payment_method_errors: Vec<PaymentMethodError>,
    #[serde(default)]
    pub payout_methods: Vec<PaymentMethod>,
    #[serde(default)]
    pub payout_method_errors: Vec<PaymentMethodError>,
}

impl PaybisQuote {
    pub fn payment_method(&self) -> Option<&PaymentMethod> {
        accepted_method(&self.payment_methods, &self.payment_method_errors)
    }

    pub fn payout_method(&self) -> Option<&PaymentMethod> {
        accepted_method(&self.payout_methods, &self.payout_method_errors)
    }
}

fn accepted_method<'a>(methods: &'a [PaymentMethod], errors: &[PaymentMethodError]) -> Option<&'a PaymentMethod> {
    methods.iter().find(|method| errors.iter().all(|error| error.id != method.id))
}

#[derive(Debug, Clone, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct PaymentMethod {
    pub id: String,
    pub amount_from: AmountInfo,
    pub amount_to: AmountInfo,
}

#[derive(Debug, Clone, Deserialize)]
pub struct PaymentMethodError {
    #[serde(alias = "paymentMethod", alias = "payoutMethod")]
    pub id: String,
}

#[derive(Debug, Clone, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct AmountInfo {
    pub amount: String,
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn test_payment_method_skips_refused_methods() {
        let quote: PaybisQuote = serde_json::from_str(include_str!("../../../../testdata/paybis/quote_buy.json")).unwrap();

        assert_eq!(quote.payment_method().map(|method| method.id.as_str()), Some("gem-wallet-credit-card"));
        assert!(quote.payout_method().is_none());
    }

    #[test]
    fn test_payout_method_is_none_when_every_method_is_refused() {
        let quote: PaybisQuote = serde_json::from_str(include_str!("../../../../testdata/paybis/quote_sell.json")).unwrap();

        assert_eq!(quote.payout_methods.len(), 2);
        assert!(quote.payout_method().is_none());
    }
}
