use super::*;
use crateseek_protocol::{
    ConnectionType, ProtocolError, ServerResponse, read_distributed_message, read_peer_message,
    read_server_response,
};
use tokio::net::tcp::OwnedReadHalf;
use tokio::sync::mpsc;
use tokio::time::timeout;

pub(super) async fn read_peer_loop(
    mut reader: OwnedReadHalf,
    conn_id: u64,
    username: String,
    conn_type: ConnectionType,
    tx: mpsc::Sender<PeerEvent>,
    idle: Duration,
) {
    loop {
        match conn_type {
            ConnectionType::Peer => {
                let result = timeout(idle, read_peer_message(&mut reader)).await;
                match result {
                    Ok(Ok(Some(message))) => {
                        if tx
                            .send(PeerEvent::Message {
                                conn_id,
                                username: username.clone(),
                                conn_type,
                                message,
                            })
                            .await
                            .is_err()
                        {
                            break;
                        }
                    }
                    Ok(Ok(None)) | Ok(Err(_)) | Err(_) => break,
                }
            }
            ConnectionType::Distributed => {
                let result = timeout(idle, read_distributed_message(&mut reader)).await;
                match result {
                    Ok(Ok(Some(message))) => {
                        if tx
                            .send(PeerEvent::Distributed {
                                conn_id,
                                username: username.clone(),
                                message,
                            })
                            .await
                            .is_err()
                        {
                            break;
                        }
                    }
                    Ok(Ok(None)) | Ok(Err(_)) | Err(_) => break,
                }
            }
            ConnectionType::File => break,
        }
    }
    let _ = tx
        .send(PeerEvent::Closed {
            conn_id,
            key: (username, conn_type),
        })
        .await;
}

fn fatal_server_error(err: &ProtocolError) -> bool {
    matches!(
        err,
        ProtocolError::Io(_)
            | ProtocolError::UnexpectedEof
            | ProtocolError::InvalidFrameLength(_)
            | ProtocolError::FrameTooLarge { .. }
    )
}

pub(super) async fn read_server_loop(
    mut reader: OwnedReadHalf,
    tx: mpsc::Sender<Result<ServerResponse, CoreError>>,
) {
    loop {
        match read_server_response(&mut reader).await {
            Ok(Some(message)) => {
                if tx.send(Ok(message)).await.is_err() {
                    break;
                }
            }
            Ok(None) => {
                let _ = tx.send(Err(CoreError::ServerClosed)).await;
                break;
            }
            Err(err) if fatal_server_error(&err) => {
                let _ = tx.send(Err(err.into())).await;
                break;
            }
            Err(err) => {
                tracing::debug!(error = %err, "ignoring malformed server message");
            }
        }
    }
}
