use crateseek_mockslsk::{MockServer, MockServerConfig};
use crateseek_protocol::{
    ConnectionType, LoginRequest, LoginResponse, ServerRequest, ServerResponse,
    read_server_response, write_server_request,
};
use std::time::{Duration, Instant};
use tokio::net::TcpStream;
use tokio::time::timeout;

async fn login(stream: &mut TcpStream, username: &str, password: &str) {
    write_server_request(
        stream,
        &ServerRequest::Login(LoginRequest::new(username, password)),
    )
    .await
    .expect("write login");
    let response = timeout(Duration::from_secs(2), read_server_response(stream))
        .await
        .expect("login timeout")
        .expect("read login")
        .expect("login response");
    assert!(matches!(
        response,
        ServerResponse::Login(LoginResponse::Accepted { .. })
    ));
}

#[tokio::test]
async fn response_delay_delays_login_response() {
    let server = MockServer::start(
        MockServerConfig::new()
            .with_user("alice", "secret")
            .with_response_delay(Duration::from_millis(80)),
    )
    .await
    .expect("server");
    let mut stream = TcpStream::connect(server.addr()).await.expect("connect");
    let started = Instant::now();
    login(&mut stream, "alice", "secret").await;
    assert!(started.elapsed() >= Duration::from_millis(60));
}

#[tokio::test]
async fn connect_failure_returns_cant_connect_response() {
    let server = MockServer::start(
        MockServerConfig::new()
            .with_user("alice", "secret")
            .with_connect_failure(),
    )
    .await
    .expect("server");
    let mut stream = TcpStream::connect(server.addr()).await.expect("connect");
    login(&mut stream, "alice", "secret").await;
    write_server_request(
        &mut stream,
        &ServerRequest::ConnectToPeer {
            token: 7,
            username: "bob".to_owned(),
            connection_type: ConnectionType::Peer,
        },
    )
    .await
    .expect("write connect to peer");
    let response = timeout(Duration::from_secs(2), read_server_response(&mut stream))
        .await
        .expect("response timeout")
        .expect("read response")
        .expect("response");
    assert!(matches!(
        response,
        ServerResponse::CantConnectToPeer { token: 7, username } if username == "bob"
    ));
}
