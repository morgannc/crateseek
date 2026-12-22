use crate::codec::{Reader, Writer};
use crate::error::ProtocolError;
use crate::{CLIENT_MAJOR_VERSION, CLIENT_MINOR_VERSION, ConnectionType};
use md5::{Digest, Md5};

pub type EncodeResult = Result<Vec<u8>, ProtocolError>;

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct LoginRequest {
    pub username: String,
    pub password: String,
    pub major_version: u32,
    pub minor_version: u32,
}

impl LoginRequest {
    pub fn new(username: impl Into<String>, password: impl Into<String>) -> Self {
        Self {
            username: username.into(),
            password: password.into(),
            major_version: CLIENT_MAJOR_VERSION,
            minor_version: CLIENT_MINOR_VERSION,
        }
    }
}

fn md5_hex(bytes: &[u8]) -> String {
    let mut hasher = Md5::new();
    hasher.update(bytes);
    let digest = hasher.finalize();
    digest.iter().map(|byte| format!("{byte:02x}")).collect()
}

pub fn login_checksum(username: &str, password: &str) -> String {
    let mut combined = String::with_capacity(username.len() + password.len());
    combined.push_str(username);
    combined.push_str(password);
    md5_hex(combined.as_bytes())
}

pub fn password_checksum(password: &str) -> String {
    md5_hex(password.as_bytes())
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub enum ServerRequest {
    Login(LoginRequest),
    SetWaitPort(u32),
    GetPeerAddress(String),
    ConnectToPeer {
        token: u32,
        username: String,
        connection_type: ConnectionType,
    },
    FileSearch {
        token: u32,
        query: String,
    },
    UserSearch {
        username: String,
        token: u32,
        query: String,
    },
    HaveNoParent(bool),
    AcceptChildren(bool),
    CantConnectToPeer {
        token: u32,
        username: String,
    },
    BranchLevel(i32),
    BranchRoot(String),
}

impl ServerRequest {
    pub fn encode(&self) -> EncodeResult {
        let mut w = Writer::new();
        match self {
            Self::Login(login) => {
                w.write_u32(1);
                w.write_string(&login.username)?;
                w.write_string(&login.password)?;
                w.write_u32(login.major_version);
                w.write_string(&login_checksum(&login.username, &login.password))?;
                w.write_u32(login.minor_version);
            }
            Self::SetWaitPort(port) => {
                w.write_u32(2);
                w.write_u32(*port);
            }
            Self::GetPeerAddress(username) => {
                w.write_u32(3);
                w.write_string(username)?;
            }
            Self::ConnectToPeer {
                token,
                username,
                connection_type,
            } => {
                w.write_u32(18);
                w.write_u32(*token);
                w.write_string(username)?;
                w.write_string(connection_type.as_str())?;
            }
            Self::FileSearch { token, query } => {
                w.write_u32(26);
                w.write_u32(*token);
                w.write_string(query)?;
            }
            Self::UserSearch {
                username,
                token,
                query,
            } => {
                w.write_u32(42);
                w.write_string(username)?;
                w.write_u32(*token);
                w.write_string(query)?;
            }
            Self::HaveNoParent(no_parent) => {
                w.write_u32(71);
                w.write_bool(*no_parent);
            }
            Self::AcceptChildren(accept) => {
                w.write_u32(100);
                w.write_bool(*accept);
            }
            Self::CantConnectToPeer { token, username } => {
                w.write_u32(1001);
                w.write_u32(*token);
                w.write_string(username)?;
            }
            Self::BranchLevel(level) => {
                w.write_u32(126);
                w.write_i32(*level);
            }
            Self::BranchRoot(username) => {
                w.write_u32(127);
                w.write_string(username)?;
            }
        }
        Ok(w.finish())
    }

    pub fn decode(body: &[u8]) -> Result<Self, ProtocolError> {
        let mut r = Reader::new(body);
        let code = r.read_u32()?;
        let kind = "server request";
        match code {
            1 => {
                let username = r.read_string()?;
                let password = r.read_string()?;
                let major_version = r.read_u32()?;
                let checksum = r.read_string()?;
                let minor_version = r.read_u32()?;
                if checksum != login_checksum(&username, &password) {
                    return Err(ProtocolError::InvalidChecksum);
                }
                Ok(Self::Login(LoginRequest {
                    username,
                    password,
                    major_version,
                    minor_version,
                }))
            }
            2 => Ok(Self::SetWaitPort(r.read_u32()?)),
            3 => Ok(Self::GetPeerAddress(r.read_string()?)),
            18 => Ok(Self::ConnectToPeer {
                token: r.read_u32()?,
                username: r.read_string()?,
                connection_type: ConnectionType::parse(&r.read_string()?)?,
            }),
            26 => Ok(Self::FileSearch {
                token: r.read_u32()?,
                query: r.read_string()?,
            }),
            42 => Ok(Self::UserSearch {
                username: r.read_string()?,
                token: r.read_u32()?,
                query: r.read_string()?,
            }),
            71 => Ok(Self::HaveNoParent(r.read_bool()?)),
            100 => Ok(Self::AcceptChildren(r.read_bool()?)),
            1001 => Ok(Self::CantConnectToPeer {
                token: r.read_u32()?,
                username: r.read_string()?,
            }),
            126 => Ok(Self::BranchLevel(r.read_i32()?)),
            127 => Ok(Self::BranchRoot(r.read_string()?)),
            other => Err(ProtocolError::UnknownCode { kind, code: other }),
        }
    }
}

pub fn default_login() -> LoginRequest {
    LoginRequest {
        username: String::new(),
        password: String::new(),
        major_version: CLIENT_MAJOR_VERSION,
        minor_version: CLIENT_MINOR_VERSION,
    }
}
