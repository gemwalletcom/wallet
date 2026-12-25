use gem_encoding::decode_base64_url;
use serde::Deserialize;

const MAX_TOKEN_LEN: usize = 4096;

#[derive(Clone, Debug, PartialEq)]
pub(super) struct PartnerToken {
    pub token: String,
    pub expires_at: u64,
}

#[derive(Deserialize)]
pub(super) struct PartnerTokenResponse {
    pub token: String,
}

#[derive(Deserialize)]
struct PartnerTokenClaims {
    exp: u64,
}

pub(super) fn map_token(response: PartnerTokenResponse) -> Option<PartnerToken> {
    if response.token.len() > MAX_TOKEN_LEN || !response.token.bytes().all(|byte| byte.is_ascii_graphic()) {
        return None;
    }
    let [_, claims, _] = response.token.split('.').collect::<Vec<_>>()[..] else {
        return None;
    };
    let claims = decode_base64_url(claims).ok()?;
    let expires_at = serde_json::from_slice::<PartnerTokenClaims>(&claims).ok()?.exp;
    Some(PartnerToken { token: response.token, expires_at })
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::testkit::mock_partner_token;

    #[test]
    fn test_map_token() {
        let token = mock_partner_token(r#"{"sub":"Gem","exp":1800000000}"#);

        assert_eq!(map_token(PartnerTokenResponse { token: token.clone() }), Some(PartnerToken { token, expires_at: 1_800_000_000 }));
        assert_eq!(map_token(PartnerTokenResponse { token: "header.signature".to_string() }), None);
        assert_eq!(map_token(PartnerTokenResponse { token: mock_partner_token("{}") }), None);
    }

    #[test]
    fn test_map_token_rejects_a_token_no_header_can_carry() {
        let token = mock_partner_token(r#"{"exp":1800000000}"#);

        for suffix in ["\n", " ", "ü", ".extra", &"a".repeat(MAX_TOKEN_LEN)] {
            assert_eq!(map_token(PartnerTokenResponse { token: format!("{token}{suffix}") }), None);
        }
    }
}
