use crate::error::CoreError;
use crateseek_protocol::{
    ConnectionType, PeerInitMessage, ProtocolError, read_peer_init, write_peer_init,
};
use std::net::SocketAddr;
use std::time::Duration;
use tokio::io::AsyncWriteExt;
use tokio::net::TcpStream;
use tokio::time::timeout;

async fn wrap_timeout<F, T>(
    what: &'static str,
    duration: Duration,
    future: F,
) -> Result<T, CoreError>
where
    F: std::future::Future<Output = Result<T, ProtocolError>>,
{
    match timeout(duration, future).await {
        Ok(result) => Ok(result?),
        Err(_) => Err(CoreError::Timeout(what)),
    }
}

pub async fn connect_tcp(addr: SocketAddr, duration: Duration) -> Result<TcpStream, CoreError> {
    match timeout(duration, TcpStream::connect(addr)).await {
        Ok(Ok(stream)) => {
            let _ = stream.set_nodelay(true);
            Ok(stream)
        }
        Ok(Err(err)) => Err(CoreError::Io(err)),
        Err(_) => Err(CoreError::Timeout("tcp connect")),
    }
}

pub async fn dial_direct(
    addr: SocketAddr,
    our_username: &str,
    connection_type: ConnectionType,
    duration: Duration,
) -> Result<TcpStream, CoreError> {
    let mut stream = connect_tcp(addr, duration).await?;
    let init = PeerInitMessage::PeerInit {
        username: our_username.to_owned(),
        connection_type,
        token: 0,
    };
    wrap_timeout("peer init", duration, async {
        write_peer_init(&mut stream, &init).await?;
        stream.flush().await.map_err(ProtocolError::from)
    })
    .await?;
    Ok(stream)
}

pub async fn dial_pierce(
    addr: SocketAddr,
    token: u32,
    duration: Duration,
) -> Result<TcpStream, CoreError> {
    let mut stream = connect_tcp(addr, duration).await?;
    let init = PeerInitMessage::PierceFireWall { token };
    wrap_timeout("pierce firewall", duration, async {
        write_peer_init(&mut stream, &init).await?;
        stream.flush().await.map_err(ProtocolError::from)
    })
    .await?;
    Ok(stream)
}

pub async fn accept_handshake(
    mut stream: TcpStream,
    duration: Duration,
) -> Result<(TcpStream, PeerInitMessage), CoreError> {
    let message = match timeout(duration, read_peer_init(&mut stream)).await {
        Ok(Ok(Some(msg))) => msg,
        Ok(Ok(None)) => return Err(CoreError::ConnectionClosed),
        Ok(Err(err)) => return Err(CoreError::Protocol(err)),
        Err(_) => return Err(CoreError::Timeout("peer handshake")),
    };
    Ok((stream, message))
}
