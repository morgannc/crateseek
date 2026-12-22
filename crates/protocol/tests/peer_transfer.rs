use crateseek_protocol::{PeerMessage, read_peer_message, write_peer_message};
use tokio::io::AsyncWriteExt;

#[tokio::test]
async fn accepted_transfer_response_omits_file_size_on_wire() {
    let message = PeerMessage::TransferResponse {
        token: 9,
        allowed: true,
        reason: None,
        file_size: None,
    };
    let encoded = message.encode().expect("encode");
    assert_eq!(encoded.len(), 9);
    assert_eq!(PeerMessage::decode(&encoded).expect("decode"), message);

    let (mut writer, mut reader) = tokio::io::duplex(64);
    write_peer_message(&mut writer, &message)
        .await
        .expect("write");
    writer.shutdown().await.expect("shutdown");
    let read = read_peer_message(&mut reader)
        .await
        .expect("read")
        .expect("message");
    assert_eq!(read, message);
}

#[test]
fn accepted_transfer_response_accepts_legacy_file_size() {
    let mut encoded = 41u32.to_le_bytes().to_vec();
    encoded.extend_from_slice(&7u32.to_le_bytes());
    encoded.push(1);
    encoded.extend_from_slice(&4242u64.to_le_bytes());
    let decoded = PeerMessage::decode(&encoded).expect("decode");
    assert_eq!(
        decoded,
        PeerMessage::TransferResponse {
            token: 7,
            allowed: true,
            reason: None,
            file_size: Some(4242),
        }
    );
}

#[test]
fn denied_transfer_response_keeps_reason_without_file_size() {
    let message = PeerMessage::TransferResponse {
        token: 3,
        allowed: false,
        reason: Some("Queued".to_owned()),
        file_size: None,
    };
    let encoded = message.encode().expect("encode");
    assert_eq!(PeerMessage::decode(&encoded).expect("decode"), message);
}
