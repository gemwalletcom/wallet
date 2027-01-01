use std::error::Error;

use fiat::IpAddressProvider;

pub(crate) async fn client_country(ip_addresses: &dyn IpAddressProvider, ip_address: &str, country: Option<&str>) -> Result<String, Box<dyn Error + Send + Sync>> {
    match country {
        Some(country) => Ok(country.to_string()),
        None => Ok(ip_addresses.get_ip_address(ip_address).await?.alpha2),
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::testkit::CountingIpAddressProvider;

    #[tokio::test]
    async fn test_client_country() {
        let ip_addresses = CountingIpAddressProvider::default();

        assert_eq!(client_country(&ip_addresses, "192.0.2.1", Some("US")).await.unwrap(), "US");
        assert_eq!(ip_addresses.lookups(), 0);

        assert_eq!(client_country(&ip_addresses, "192.0.2.1", None).await.unwrap(), "DE");
        assert_eq!(ip_addresses.lookups(), 1);
    }
}
