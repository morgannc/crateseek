use super::*;
use tokio::time::timeout;
pub async fn resolve_server_addr() -> Result<SocketAddr, CoreError> {
    let mut addrs = timeout(
        Duration::from_secs(10),
        tokio::net::lookup_host(DEFAULT_SERVER_ADDR),
    )
    .await
    .map_err(|_| CoreError::Timeout("dns lookup"))?
    .map_err(CoreError::Io)?;
    addrs
        .next()
        .ok_or_else(|| CoreError::InvalidInput("server address did not resolve".to_owned()))
}
