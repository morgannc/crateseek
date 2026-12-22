use super::*;
use tokio::time::timeout;

pub async fn resolve_server_addr() -> Result<SocketAddr, CoreError> {
    resolve_addr_str(DEFAULT_SERVER_ADDR).await
}

pub async fn resolve_addr_str(addr: &str) -> Result<SocketAddr, CoreError> {
    let addrs = timeout(Duration::from_secs(10), tokio::net::lookup_host(addr))
        .await
        .map_err(|_| CoreError::Timeout("dns lookup"))?
        .map_err(CoreError::Io)?;
    first_addr(addrs)
}

fn first_addr<I: Iterator<Item = SocketAddr>>(mut addrs: I) -> Result<SocketAddr, CoreError> {
    addrs
        .next()
        .ok_or_else(|| CoreError::InvalidInput("server address did not resolve".to_owned()))
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn default_server_uses_soulseek_port() {
        assert_eq!(DEFAULT_SERVER_ADDR, "server.slsknet.org:2242");
    }

    #[tokio::test]
    async fn resolves_numeric_address_without_network() {
        let resolved = resolve_addr_str("127.0.0.1:2242")
            .await
            .expect("resolve numeric");
        assert_eq!(resolved, SocketAddr::from(([127, 0, 0, 1], 2242)));
    }

    #[tokio::test]
    async fn rejects_invalid_address() {
        let result = resolve_addr_str("127.0.0.1:notaport").await;
        assert!(result.is_err());
    }

    #[test]
    fn empty_resolution_is_invalid_input() {
        let result = first_addr(std::iter::empty());
        assert!(matches!(result, Err(CoreError::InvalidInput(_))));
    }
}
