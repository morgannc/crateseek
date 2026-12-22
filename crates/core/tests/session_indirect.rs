use crateseek_core::{ClientConfig, CoreError, Session, SessionEvent};
use crateseek_mockslsk::{MockServer, MockServerConfig};
use crateseek_protocol::{
    ConnectToPeerResponse, ConnectionType, DistributedMessage, DistributedSearch, FileTransferInit,
    PeerInitMessage, ServerRequest, ServerResponse, read_peer_init, write_peer_init,
};
use std::net::Ipv4Addr;
use std::time::Duration;
use tokio::io::{AsyncReadExt, AsyncWriteExt};
use tokio::net::{TcpListener, TcpStream};
use tokio::time::timeout;

const CONNECT_TIMEOUT: Duration = Duration::from_secs(2);

fn config(server: &MockServer) -> ClientConfig {
    let mut config = ClientConfig::new("alice", "secret", server.addr()).with_listen_port(0);
    config.connect_timeout = CONNECT_TIMEOUT;
    config.io_timeout = CONNECT_TIMEOUT;
    config
}

async fn wait_ready(session: &mut Session) {
    match timeout(
        Duration::from_secs(2),
        session.next_event(Duration::from_secs(1)),
    )
    .await
    .expect("ready timeout")
    .expect("ready")
    {
        SessionEvent::Ready { .. } => {}
        other => panic!("unexpected event: {other:?}"),
    }
}

async fn wait_file_event(session: &mut Session) -> SessionEvent {
    timeout(Duration::from_secs(5), async {
        loop {
            match session.next_event(Duration::from_millis(50)).await {
                Ok(event @ SessionEvent::FileConnection { .. }) => break event,
                Ok(event @ SessionEvent::FileConnectionFailed { .. }) => break event,
                Ok(_) | Err(CoreError::Timeout(_)) => continue,
                Err(err) => panic!("session error: {err}"),
            }
        }
    })
    .await
    .expect("file event timeout")
}

async fn wait_connect_token(server: &MockServer, session: &mut Session, username: &str) -> u32 {
    timeout(Duration::from_secs(5), async {
        loop {
            let _ = session.next_event(Duration::from_millis(20)).await;
            let found = server
                .received_requests()
                .into_iter()
                .find_map(|request| match request {
                    ServerRequest::ConnectToPeer {
                        token,
                        username: target,
                        connection_type: ConnectionType::File,
                    } if target == username => Some(token),
                    _ => None,
                });
            if let Some(token) = found {
                break token;
            }
        }
    })
    .await
    .expect("connect to peer request timeout")
}

fn embedded_search(token: u32) -> ServerResponse {
    let encoded = DistributedMessage::Search(DistributedSearch::new("dave", token, "track"))
        .encode()
        .expect("encode search");
    ServerResponse::EmbeddedMessage {
        distrib_code: encoded[0],
        distrib_payload: encoded[1..].to_vec(),
    }
}

async fn closed_addr() -> std::net::SocketAddr {
    let listener = TcpListener::bind("127.0.0.1:0").await.expect("bound");
    let addr = listener.local_addr().expect("addr");
    drop(listener);
    addr
}

#[tokio::test]
async fn uploader_indirect_fallback_sends_connect_to_peer_and_file_init() {
    let server = MockServer::start(MockServerConfig::new().with_user("alice", "secret"))
        .await
        .expect("server");
    server.register_peer_address("bob", closed_addr().await);
    let mut session = Session::connect(config(&server)).await.expect("connect");
    wait_ready(&mut session).await;

    session
        .open_file_connection("bob", 42)
        .await
        .expect("open file connection");
    let server_token = wait_connect_token(&server, &mut session, "bob").await;

    let mut peer = TcpStream::connect(("127.0.0.1", session.listen_port()))
        .await
        .expect("dial listener");
    write_peer_init(
        &mut peer,
        &PeerInitMessage::PierceFireWall {
            token: server_token,
        },
    )
    .await
    .expect("pierce");
    peer.flush().await.expect("flush pierce");

    let event = wait_file_event(&mut session).await;
    match event {
        SessionEvent::FileConnection {
            username,
            token,
            outgoing,
            stream,
        } => {
            assert_eq!(username, "bob");
            assert_eq!(token, 42);
            assert!(outgoing);
            drop(stream);
        }
        other => panic!("unexpected event: {other:?}"),
    }
    let mut token_bytes = [0u8; 4];
    timeout(CONNECT_TIMEOUT, peer.read_exact(&mut token_bytes))
        .await
        .expect("read timeout")
        .expect("read init");
    assert_eq!(
        FileTransferInit::decode(&token_bytes)
            .expect("decode init")
            .token,
        42
    );
}

#[tokio::test]
async fn downloader_dials_peer_for_incoming_connect_to_peer_file() {
    let server = MockServer::start(MockServerConfig::new().with_user("alice", "secret"))
        .await
        .expect("server");
    let mut session = Session::connect(config(&server)).await.expect("connect");
    wait_ready(&mut session).await;

    let listener = TcpListener::bind("127.0.0.1:0").await.expect("listener");
    let addr = listener.local_addr().expect("addr");
    let peer_task = tokio::spawn(async move {
        let (mut stream, _) = listener.accept().await.expect("accept");
        let init = timeout(CONNECT_TIMEOUT, read_peer_init(&mut stream))
            .await
            .expect("init timeout")
            .expect("read init")
            .expect("init");
        assert_eq!(init, PeerInitMessage::PierceFireWall { token: 55 });
        stream
            .write_all(&FileTransferInit { token: 77 }.encode())
            .await
            .expect("write init");
        stream.flush().await.expect("flush init");
        stream
    });
    server
        .push_to_client(
            "alice",
            ServerResponse::ConnectToPeer(ConnectToPeerResponse {
                username: "bob".to_owned(),
                connection_type: ConnectionType::File,
                ip: Ipv4Addr::LOCALHOST,
                port: u32::from(addr.port()),
                token: 55,
                privileged: false,
                obfuscation_type: 0,
                obfuscated_port: 0,
            }),
        )
        .await
        .expect("push connect to peer");

    let event = wait_file_event(&mut session).await;
    match event {
        SessionEvent::FileConnection {
            username,
            token,
            outgoing,
            stream,
        } => {
            assert_eq!(username, "bob");
            assert_eq!(token, 77);
            assert!(!outgoing);
            drop(stream);
        }
        other => panic!("unexpected event: {other:?}"),
    }
    let _peer_stream = timeout(Duration::from_secs(2), peer_task)
        .await
        .expect("peer task timeout")
        .expect("peer task");
}

#[tokio::test]
async fn incoming_file_dial_failure_reports_cant_connect_to_peer() {
    let server = MockServer::start(MockServerConfig::new().with_user("alice", "secret"))
        .await
        .expect("server");
    let mut session = Session::connect(config(&server)).await.expect("connect");
    wait_ready(&mut session).await;

    let addr = closed_addr().await;
    server
        .push_to_client(
            "alice",
            ServerResponse::ConnectToPeer(ConnectToPeerResponse {
                username: "bob".to_owned(),
                connection_type: ConnectionType::File,
                ip: Ipv4Addr::LOCALHOST,
                port: u32::from(addr.port()),
                token: 55,
                privileged: false,
                obfuscation_type: 0,
                obfuscated_port: 0,
            }),
        )
        .await
        .expect("push connect to peer");

    timeout(Duration::from_secs(5), async {
        loop {
            let _ = session.next_event(Duration::from_millis(20)).await;
            if server.received_requests().into_iter().any(|request| {
                matches!(
                    request,
                    ServerRequest::CantConnectToPeer {
                        token: 55,
                        ref username
                    } if username == "bob"
                )
            }) {
                break;
            }
        }
    })
    .await
    .expect("cant connect request timeout");

    server
        .push_to_client("alice", embedded_search(91))
        .await
        .expect("push search");
    let alive = timeout(Duration::from_secs(2), async {
        loop {
            match session.next_event(Duration::from_millis(50)).await {
                Ok(SessionEvent::DistributedSearch { token: 91, .. }) => break true,
                Ok(_) | Err(CoreError::Timeout(_)) => continue,
                Err(_) => break false,
            }
        }
    })
    .await
    .expect("session alive timeout");
    assert!(alive);
}

#[tokio::test]
async fn cant_connect_to_peer_file_emits_file_connection_failed() {
    let server = MockServer::start(MockServerConfig::new().with_user("alice", "secret"))
        .await
        .expect("server");
    server.register_peer_address("bob", closed_addr().await);
    let mut session = Session::connect(config(&server)).await.expect("connect");
    wait_ready(&mut session).await;

    session
        .open_file_connection("bob", 42)
        .await
        .expect("open file connection");
    let server_token = wait_connect_token(&server, &mut session, "bob").await;
    server
        .push_to_client(
            "alice",
            ServerResponse::CantConnectToPeer {
                token: server_token,
            },
        )
        .await
        .expect("push cant connect");

    let event = wait_file_event(&mut session).await;
    match event {
        SessionEvent::FileConnectionFailed {
            username,
            token,
            reason,
        } => {
            assert_eq!(username, "bob");
            assert_eq!(token, 42);
            assert!(!reason.is_empty());
        }
        other => panic!("unexpected event: {other:?}"),
    }
}
