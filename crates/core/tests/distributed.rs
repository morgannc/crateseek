use crateseek_core::{ClientConfig, Session, SessionEvent, ShareIndex};
use crateseek_mockslsk::{MockPeer, MockPeerConfig, MockServer, MockServerConfig};
use crateseek_protocol::{
    ConnectionType, DistributedMessage, DistributedSearch, FileAttribute, ParentCandidate,
    PeerInitMessage, PeerMessage, ShareFolder, SharedFile, read_distributed_message,
    write_distributed_message, write_peer_init,
};
use std::net::Ipv4Addr;
use std::time::Duration;
use tokio::net::TcpStream;
use tokio::time::timeout;

fn shares() -> ShareIndex {
    ShareIndex::new(vec![ShareFolder {
        path: "Music\\Album".to_owned(),
        files: vec![SharedFile {
            path: "track.mp3".to_owned(),
            size: 4242,
            extension: String::new(),
            attributes: vec![FileAttribute {
                code: 0,
                value: 320,
            }],
        }],
    }])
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

async fn wait_for_distributed_search(
    session: &mut Session,
    expected_token: u32,
) -> (String, String) {
    timeout(Duration::from_secs(5), async {
        loop {
            match session.next_event(Duration::from_secs(1)).await {
                Ok(SessionEvent::DistributedSearch { from, token, query })
                    if token == expected_token =>
                {
                    return (from, query);
                }
                Ok(_) => continue,
                Err(err) => panic!("session error: {err}"),
            }
        }
    })
    .await
    .expect("distributed search timeout")
}

async fn wait_for_search_response(
    session: &mut Session,
    searcher: &MockPeer,
    token: u32,
) -> PeerMessage {
    timeout(Duration::from_secs(5), async {
        loop {
            let _ = session.next_event(Duration::from_millis(100)).await;
            if let Some(message) = searcher
                .received_messages()
                .into_iter()
                .find(|message| {
                    matches!(message, PeerMessage::FileSearchResponse(response) if response.token == token)
                })
            {
                return message;
            }
            tokio::time::sleep(Duration::from_millis(20)).await;
        }
    })
    .await
    .expect("search response timeout")
}

async fn connect_distributed(session: &mut Session, username: &str) -> TcpStream {
    let mut stream = TcpStream::connect(("127.0.0.1", session.listen_port()))
        .await
        .expect("connect listener");
    write_peer_init(
        &mut stream,
        &PeerInitMessage::PeerInit {
            username: username.to_owned(),
            connection_type: ConnectionType::Distributed,
            token: 0,
        },
    )
    .await
    .expect("write init");
    timeout(
        Duration::from_secs(2),
        session.next_event(Duration::from_secs(1)),
    )
    .await
    .expect("handshake timeout")
    .expect("handshake");
    stream
}

#[tokio::test]
async fn possible_parent_is_adopted_and_branch_messages_propagate() {
    let parent = MockPeer::start(
        MockPeerConfig::new("parent").with_distributed_messages(vec![
            DistributedMessage::BranchRoot("root".to_owned()),
            DistributedMessage::Search(DistributedSearch::new("dave", 77, "track")),
        ]),
    )
    .await
    .expect("parent");
    let searcher = MockPeer::start(MockPeerConfig::new("dave"))
        .await
        .expect("searcher");
    let server = MockServer::start(
        MockServerConfig::new()
            .with_user("alice", "secret")
            .with_possible_parents(vec![ParentCandidate {
                username: "parent".to_owned(),
                ip: Ipv4Addr::LOCALHOST,
                port: u32::from(parent.addr().port()),
            }]),
    )
    .await
    .expect("server");
    server.register_peer(&searcher);

    let config = ClientConfig::new("alice", "secret", server.addr())
        .with_listen_port(0)
        .with_shares(shares());
    let mut session = Session::connect(config).await.expect("connect");
    wait_ready(&mut session).await;

    let (from, query) = wait_for_distributed_search(&mut session, 77).await;
    assert_eq!(from, "dave");
    assert_eq!(query, "track");
    let response = wait_for_search_response(&mut session, &searcher, 77).await;
    match response {
        PeerMessage::FileSearchResponse(response) => {
            assert_eq!(response.public_files.len(), 1);
        }
        other => panic!("unexpected message: {other:?}"),
    }

    let mut child = connect_distributed(&mut session, "child").await;
    let branch_level = timeout(Duration::from_secs(2), read_distributed_message(&mut child))
        .await
        .expect("level timeout")
        .expect("read level")
        .expect("level message");
    let branch_root = timeout(Duration::from_secs(2), read_distributed_message(&mut child))
        .await
        .expect("root timeout")
        .expect("read root")
        .expect("root message");
    assert_eq!(branch_level, DistributedMessage::BranchLevel(1));
    assert_eq!(
        branch_root,
        DistributedMessage::BranchRoot("root".to_owned())
    );
}

#[tokio::test]
async fn d_connection_unpacks_and_forwards_embedded_search() {
    let server = MockServer::start(MockServerConfig::new().with_user("alice", "secret"))
        .await
        .expect("server");
    let searcher = MockPeer::start(MockPeerConfig::new("dave"))
        .await
        .expect("searcher");
    server.register_peer(&searcher);
    let config = ClientConfig::new("alice", "secret", server.addr())
        .with_listen_port(0)
        .with_shares(shares());
    let mut session = Session::connect(config).await.expect("connect");
    wait_ready(&mut session).await;

    let mut child = connect_distributed(&mut session, "child").await;
    let _ = timeout(Duration::from_secs(2), read_distributed_message(&mut child))
        .await
        .expect("child level timeout")
        .expect("child level");
    let _ = timeout(Duration::from_secs(2), read_distributed_message(&mut child))
        .await
        .expect("child root timeout")
        .expect("child root");

    let mut parent = connect_distributed(&mut session, "parent").await;
    let _ = timeout(
        Duration::from_secs(2),
        read_distributed_message(&mut parent),
    )
    .await
    .expect("parent level timeout")
    .expect("parent level");
    let _ = timeout(
        Duration::from_secs(2),
        read_distributed_message(&mut parent),
    )
    .await
    .expect("parent root timeout")
    .expect("parent root");

    let search = DistributedSearch::new("dave", 88, "track");
    let inner = DistributedMessage::Search(search.clone())
        .encode()
        .expect("encode search");
    let embedded = DistributedMessage::EmbeddedMessage {
        distrib_code: inner[0],
        distrib_payload: inner[1..].to_vec(),
    };
    write_distributed_message(&mut parent, &embedded)
        .await
        .expect("write embedded");

    let (from, query) = wait_for_distributed_search(&mut session, 88).await;
    assert_eq!(from, "dave");
    assert_eq!(query, "track");

    let forwarded = timeout(Duration::from_secs(2), read_distributed_message(&mut child))
        .await
        .expect("forward timeout")
        .expect("read forward")
        .expect("forwarded message");
    assert_eq!(forwarded, DistributedMessage::Search(search));

    let echo = timeout(
        Duration::from_millis(200),
        read_distributed_message(&mut parent),
    )
    .await;
    assert!(echo.is_err(), "search echoed back to sender: {echo:?}");

    let response = wait_for_search_response(&mut session, &searcher, 88).await;
    assert!(matches!(response, PeerMessage::FileSearchResponse(_)));
}
