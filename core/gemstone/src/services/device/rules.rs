use primitives::Device;

pub fn needs_sync(published: &Device, local: &Device) -> bool {
    published.id != local.id
        || published.token != local.token
        || published.locale != local.locale
        || published.currency != local.currency
        || published.is_push_enabled != local.is_push_enabled
        || published.is_price_alerts_enabled != local.is_price_alerts_enabled
        || published.subscriptions_version != local.subscriptions_version
}

pub fn needs_update(remote: &Device, local: &Device) -> bool {
    needs_sync(remote, local) || remote.version != local.version
}

#[cfg(test)]
mod tests {
    use super::*;
    use primitives::DeviceLocale;
    use primitives::currency::Currency;

    #[test]
    fn test_needs_sync() {
        let published = Device::mock();

        assert!(!needs_sync(&published, &published.clone()));
        assert!(needs_sync(&published, &Device { id: "other-id".into(), ..published.clone() }));
        assert!(needs_sync(
            &published,
            &Device {
                token: "rotated-token".into(),
                ..published.clone()
            }
        ));
        assert!(needs_sync(
            &published,
            &Device {
                locale: DeviceLocale::DE,
                ..published.clone()
            }
        ));
        assert!(needs_sync(
            &published,
            &Device {
                currency: Currency::EUR,
                ..published.clone()
            }
        ));
        assert!(needs_sync(&published, &Device { is_push_enabled: false, ..published.clone() }));
        assert!(needs_sync(
            &published,
            &Device {
                is_price_alerts_enabled: Some(false),
                ..published.clone()
            }
        ));
        assert!(needs_sync(
            &published,
            &Device {
                subscriptions_version: 2,
                ..published.clone()
            }
        ));
        assert!(!needs_sync(
            &published,
            &Device {
                version: "2.0.0".into(),
                ..published.clone()
            }
        ));
        assert!(!needs_sync(&published, &Device { model: "Other".into(), ..published.clone() }));
        assert!(!needs_sync(&published, &Device { os: "iOS 18.0".into(), ..published.clone() }));
    }

    #[test]
    fn test_needs_update() {
        let remote = Device::mock();

        assert!(!needs_update(&remote, &remote.clone()));
        assert!(needs_update(&remote, &Device { version: "2.0.0".into(), ..remote.clone() }));
        assert!(needs_update(&remote, &Device { currency: Currency::EUR, ..remote.clone() }));
        assert!(!needs_update(&remote, &Device { os: "iOS 18.0".into(), ..remote.clone() }));
    }
}
