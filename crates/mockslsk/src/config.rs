use crateseek_protocol::ParentCandidate;
use std::collections::HashMap;
use std::time::Duration;

#[derive(Debug, Clone)]
pub struct LoginFailure {
    pub reason: String,
    pub detail: Option<String>,
}

#[derive(Debug, Clone)]
pub struct MockServerConfig {
    pub users: HashMap<String, String>,
    pub response_delay: Duration,
    pub login_failure: Option<LoginFailure>,
    pub possible_parents: Vec<ParentCandidate>,
    pub fail_connect_to_peer: bool,
}

impl Default for MockServerConfig {
    fn default() -> Self {
        Self {
            users: HashMap::new(),
            response_delay: Duration::ZERO,
            login_failure: None,
            possible_parents: Vec::new(),
            fail_connect_to_peer: false,
        }
    }
}

impl MockServerConfig {
    pub fn new() -> Self {
        Self::default()
    }

    pub fn with_user(mut self, username: impl Into<String>, password: impl Into<String>) -> Self {
        self.users.insert(username.into(), password.into());
        self
    }

    pub fn with_response_delay(mut self, delay: Duration) -> Self {
        self.response_delay = delay;
        self
    }

    pub fn with_login_failure(mut self, reason: impl Into<String>, detail: Option<String>) -> Self {
        self.login_failure = Some(LoginFailure {
            reason: reason.into(),
            detail,
        });
        self
    }

    pub fn with_possible_parents(mut self, parents: Vec<ParentCandidate>) -> Self {
        self.possible_parents = parents;
        self
    }

    pub fn with_connect_failure(mut self) -> Self {
        self.fail_connect_to_peer = true;
        self
    }
}
