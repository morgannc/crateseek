use crateseek_protocol::{FileSearchResponse, ShareFolder, SharedFile};

pub const DEFAULT_SEARCH_RESULT_LIMIT: usize = 200;

#[derive(Debug, Clone, Default)]
pub struct ShareIndex {
    folders: Vec<ShareFolder>,
}

impl ShareIndex {
    pub fn new(folders: Vec<ShareFolder>) -> Self {
        Self { folders }
    }

    pub fn from_files(files: Vec<SharedFile>) -> Self {
        if files.is_empty() {
            return Self::default();
        }
        Self {
            folders: vec![ShareFolder {
                path: String::new(),
                files,
            }],
        }
    }

    pub fn folders(&self) -> &[ShareFolder] {
        &self.folders
    }

    pub fn is_empty(&self) -> bool {
        self.folders.iter().all(|folder| folder.files.is_empty())
    }

    pub fn search(&self, query: &str) -> Vec<SharedFile> {
        self.search_limited(query, DEFAULT_SEARCH_RESULT_LIMIT)
    }

    pub fn search_limited(&self, query: &str, limit: usize) -> Vec<SharedFile> {
        let mut included = Vec::new();
        let mut excluded = Vec::new();
        for term in query.to_lowercase().split_whitespace() {
            if let Some(stripped) = term.strip_prefix('-') {
                if !stripped.is_empty() {
                    excluded.push(stripped.trim_start_matches('*').to_owned());
                }
            } else {
                let cleaned = term.trim_start_matches('*');
                if !cleaned.is_empty() {
                    included.push(cleaned.to_owned());
                }
            }
        }
        if included.is_empty() {
            return Vec::new();
        }

        let mut results = Vec::new();
        for folder in &self.folders {
            for file in &folder.files {
                if results.len() >= limit {
                    return results;
                }
                let haystack = format!("{}\\{}", folder.path, file.path).to_lowercase();
                if excluded.iter().any(|term| haystack.contains(term)) {
                    continue;
                }
                if included.iter().all(|term| haystack.contains(term)) {
                    results.push(file.clone());
                }
            }
        }
        results
    }

    pub fn search_response(
        &self,
        own_username: &str,
        token: u32,
        query: &str,
    ) -> Option<FileSearchResponse> {
        let files = self.search(query);
        if files.is_empty() {
            return None;
        }
        Some(FileSearchResponse {
            username: own_username.to_owned(),
            token,
            public_files: files,
            slot_available: true,
            upload_speed: 0,
            queued_uploads: 0,
            unknown: 0,
            private_files: Vec::new(),
        })
    }
}
