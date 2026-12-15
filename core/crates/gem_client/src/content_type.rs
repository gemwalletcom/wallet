use strum::{AsRefStr, EnumString};

pub const CONTENT_TYPE: &str = "Content-Type";

#[derive(Debug, Clone, PartialEq, AsRefStr, EnumString)]
pub enum ContentType {
    #[strum(serialize = "application/json")]
    ApplicationJson,
    #[strum(serialize = "text/plain")]
    TextPlain,
    #[strum(serialize = "application/x-www-form-urlencoded")]
    ApplicationFormUrlEncoded,
    #[strum(serialize = "application/x-binary")]
    ApplicationXBinary,
    #[strum(serialize = "application/x.aptos.signed_transaction+bcs")]
    ApplicationAptosBcs,
}
