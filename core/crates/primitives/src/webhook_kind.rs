use strum::AsRefStr;

#[derive(Debug, Clone, Copy, AsRefStr)]
#[strum(serialize_all = "snake_case")]
pub enum WebhookKind {
    Transactions,
    Support,
    Fiat,
}
