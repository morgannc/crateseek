use crate::peer::MockPeerConfig;
use crateseek_protocol::{DistributedMessage, read_distributed_message, write_distributed_message};
use std::sync::{Arc, Mutex};
use std::time::Duration;
use tokio::net::TcpStream;
use tokio::time::timeout;

pub(crate) async fn handle_distributed_session(
    mut stream: TcpStream,
    config: MockPeerConfig,
    received: Arc<Mutex<Vec<DistributedMessage>>>,
) {
    let initial = [
        DistributedMessage::BranchLevel(0),
        DistributedMessage::BranchRoot(config.username.clone()),
    ];
    for message in initial
        .into_iter()
        .chain(config.distributed_messages.iter().cloned())
    {
        if write_distributed_message(&mut stream, &message)
            .await
            .is_err()
        {
            return;
        }
    }
    loop {
        let message = match timeout(
            Duration::from_secs(30),
            read_distributed_message(&mut stream),
        )
        .await
        {
            Ok(Ok(Some(message))) => message,
            _ => break,
        };
        if let Ok(mut guard) = received.lock() {
            guard.push(message);
        }
    }
}
