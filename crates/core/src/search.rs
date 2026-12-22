use crate::db::{Database, now_seconds};
use crate::error::CoreError;
use crateseek_protocol::{FileSearchResponse, SharedFile};
use serde::{Deserialize, Serialize};
use std::collections::HashSet;

#[derive(Debug, Clone, Default, PartialEq, Eq, Serialize, Deserialize)]
#[serde(default)]
pub struct SearchFilters {
    pub text: String,
    pub excluded_words: Vec<String>,
    pub format: Option<String>,
    pub min_bitrate: Option<u32>,
    pub min_size: Option<u64>,
    pub max_size: Option<u64>,
    pub free_slot_only: bool,
    pub min_score: Option<u8>,
}

impl SearchFilters {
    pub fn validate(&self) -> Result<(), CoreError> {
        let text = self.text.trim();
        if text.is_empty() {
            return Err(CoreError::InvalidInput(
                "search text is required".to_owned(),
            ));
        }
        if text.chars().count() > 500 {
            return Err(CoreError::InvalidInput(
                "search text is too long".to_owned(),
            ));
        }
        if let Some(format) = &self.format {
            let cleaned = format.trim().trim_start_matches('.');
            if cleaned.len() > 16 || !cleaned.chars().all(|c| c.is_ascii_alphanumeric()) {
                return Err(CoreError::InvalidInput(
                    "format filter must be a short file extension".to_owned(),
                ));
            }
        }
        if let (Some(min), Some(max)) = (self.min_size, self.max_size)
            && min > max
        {
            return Err(CoreError::InvalidInput(
                "minimum size cannot exceed maximum size".to_owned(),
            ));
        }
        if self.excluded_words.iter().any(|word| word.len() > 100) {
            return Err(CoreError::InvalidInput(
                "excluded word is too long".to_owned(),
            ));
        }
        if let Some(score) = self.min_score
            && score > crate::score::QUALITY_MAX_SCORE
        {
            return Err(CoreError::InvalidInput(
                "minimum score must be between 0 and 100".to_owned(),
            ));
        }
        Ok(())
    }

    pub fn wire_query(&self) -> String {
        let mut query = self.text.trim().to_owned();
        let mut excluded: Vec<String> = self
            .excluded_words
            .iter()
            .flat_map(|word| word.split_whitespace())
            .map(|word| word.trim_start_matches('-').to_owned())
            .filter(|word| !word.is_empty())
            .collect();
        excluded.extend(
            query
                .split_whitespace()
                .filter_map(|term| term.strip_prefix('-'))
                .filter(|term| !term.is_empty())
                .map(str::to_owned),
        );
        for word in excluded {
            if !query
                .to_lowercase()
                .contains(&format!("-{}", word.to_lowercase()))
            {
                query.push_str(" -");
                query.push_str(&word);
            }
        }
        query
    }
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct SearchResultItem {
    pub username: String,
    pub path: String,
    pub size: u64,
    pub format: Option<String>,
    pub bitrate: Option<u32>,
    pub duration: Option<u32>,
    pub free_slot: bool,
    pub upload_speed: u32,
    pub queue_length: u32,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct SearchTab {
    pub id: i64,
    pub filters: SearchFilters,
    pub query: String,
    pub token: Option<u32>,
    pub results: Vec<SearchResultItem>,
    pub result_count: u32,
    pub stopped: bool,
    pub truncated: bool,
    pub created_at: i64,
    #[serde(skip)]
    seen: HashSet<(String, String)>,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct SearchDelta {
    pub search_id: i64,
    pub added: Vec<SearchResultItem>,
    pub result_count: u32,
    pub truncated: bool,
}

pub struct SearchManager {
    db: Database,
    max_results: usize,
    tabs: Vec<SearchTab>,
}

impl SearchManager {
    pub fn new(db: Database, max_results: usize) -> Self {
        Self {
            db,
            max_results: max_results.max(1),
            tabs: Vec::new(),
        }
    }

    pub fn set_max_results(&mut self, max_results: usize) {
        self.max_results = max_results.max(1);
    }

    pub fn max_results(&self) -> usize {
        self.max_results
    }

    pub async fn load_history(&mut self) -> Result<(), CoreError> {
        let rows = self.db.list_searches().await?;
        self.tabs = rows
            .into_iter()
            .map(|row| {
                let filters: SearchFilters =
                    serde_json::from_str(&row.filters).unwrap_or_else(|_| SearchFilters {
                        text: row.query.clone(),
                        ..SearchFilters::default()
                    });
                SearchTab {
                    id: row.id,
                    query: filters.wire_query(),
                    filters,
                    token: row.token,
                    results: Vec::new(),
                    result_count: row.result_count,
                    stopped: true,
                    truncated: false,
                    created_at: row.created_at,
                    seen: HashSet::new(),
                }
            })
            .collect();
        Ok(())
    }

    pub fn tabs(&self) -> &[SearchTab] {
        &self.tabs
    }

    pub fn tab(&self, id: i64) -> Option<&SearchTab> {
        self.tabs.iter().find(|tab| tab.id == id)
    }

    pub async fn start(&mut self, filters: SearchFilters) -> Result<SearchTab, CoreError> {
        filters.validate()?;
        let created_at = now_seconds();
        let query = filters.wire_query();
        let filters_json = serde_json::to_string(&filters)?;
        let id = self
            .db
            .insert_search(&query, &filters_json, created_at)
            .await?;
        let tab = SearchTab {
            id,
            query,
            filters,
            token: None,
            results: Vec::new(),
            result_count: 0,
            stopped: false,
            truncated: false,
            created_at,
            seen: HashSet::new(),
        };
        self.tabs.insert(0, tab.clone());
        Ok(tab)
    }

    pub async fn attach_token(&mut self, id: i64, token: u32) -> Result<(), CoreError> {
        if let Some(tab) = self.tabs.iter_mut().find(|tab| tab.id == id) {
            tab.token = Some(token);
            self.db.set_search_token(id, Some(token)).await?;
        }
        Ok(())
    }

    pub async fn stop(&mut self, id: i64) -> Result<bool, CoreError> {
        let Some(tab) = self.tabs.iter_mut().find(|tab| tab.id == id) else {
            return Ok(false);
        };
        tab.stopped = true;
        self.db.stop_search(id).await?;
        Ok(true)
    }

    pub async fn add_response(
        &mut self,
        token: u32,
        from: &str,
        response: &FileSearchResponse,
    ) -> Result<Option<SearchDelta>, CoreError> {
        let max_results = self.max_results;
        let Some(index) = self
            .tabs
            .iter()
            .position(|tab| tab.token == Some(token) && !tab.stopped)
        else {
            return Ok(None);
        };
        let tab = &mut self.tabs[index];
        let mut added = Vec::new();
        for file in response
            .public_files
            .iter()
            .chain(response.private_files.iter())
        {
            if tab.results.len() >= max_results {
                tab.truncated = true;
                break;
            }
            if !matches_filters(&tab.filters, file, response.slot_available) {
                continue;
            }
            let item = item_from_file(
                from,
                file,
                response.slot_available,
                response.upload_speed,
                response.queued_uploads,
            );
            if tab
                .filters
                .min_score
                .is_some_and(|minimum| item.quality_score().total < minimum)
            {
                continue;
            }
            if !tab.seen.insert((item.username.clone(), item.path.clone())) {
                continue;
            }
            tab.results.push(item.clone());
            added.push(item);
        }
        if added.is_empty() {
            return Ok(None);
        }
        tab.result_count = u32::try_from(tab.results.len()).unwrap_or(u32::MAX);
        let search_id = tab.id;
        let result_count = tab.result_count;
        let truncated = tab.truncated;
        self.db
            .set_search_result_count(search_id, result_count)
            .await?;
        Ok(Some(SearchDelta {
            search_id,
            added,
            result_count,
            truncated,
        }))
    }
}

fn item_from_file(
    username: &str,
    file: &SharedFile,
    free_slot: bool,
    upload_speed: u32,
    queue_length: u32,
) -> SearchResultItem {
    let extension = extension_of(&file.path);
    let bitrate = file
        .attributes
        .iter()
        .find(|attribute| attribute.code == 0)
        .map(|attribute| attribute.value);
    let duration = file
        .attributes
        .iter()
        .find(|attribute| attribute.code == 1)
        .map(|attribute| attribute.value);
    SearchResultItem {
        username: username.to_owned(),
        path: file.path.clone(),
        size: file.size,
        format: extension,
        bitrate,
        duration,
        free_slot,
        upload_speed,
        queue_length,
    }
}

fn extension_of(path: &str) -> Option<String> {
    let name = path.rsplit(['/', '\\']).next()?;
    let (_, extension) = name.rsplit_once('.')?;
    if extension.is_empty() {
        None
    } else {
        Some(extension.to_ascii_lowercase())
    }
}

fn matches_filters(filters: &SearchFilters, file: &SharedFile, free_slot: bool) -> bool {
    if filters.free_slot_only && !free_slot {
        return false;
    }
    let mut excluded: Vec<String> = filters
        .excluded_words
        .iter()
        .flat_map(|word| word.split_whitespace())
        .map(|word| word.trim_start_matches('-').to_lowercase())
        .filter(|word| !word.is_empty())
        .collect();
    let lower_path = file.path.to_lowercase();
    for term in filters.text.split_whitespace() {
        if let Some(word) = term.strip_prefix('-') {
            let word = word.trim_start_matches('*').to_lowercase();
            if !word.is_empty() {
                excluded.push(word);
            }
        }
    }
    if excluded.iter().any(|word| lower_path.contains(word)) {
        return false;
    }
    if let Some(format) = &filters.format {
        let wanted = format.trim().trim_start_matches('.').to_lowercase();
        if !wanted.is_empty() {
            let extension = extension_of(&file.path).unwrap_or_default();
            let ext_field = file.extension.trim_start_matches('.').to_lowercase();
            if extension != wanted && ext_field != wanted {
                return false;
            }
        }
    }
    let bitrate = file
        .attributes
        .iter()
        .find(|attribute| attribute.code == 0)
        .map(|attribute| attribute.value);
    if let Some(min_bitrate) = filters.min_bitrate {
        match bitrate {
            Some(bitrate) if bitrate >= min_bitrate => {}
            _ => return false,
        }
    }
    if let Some(min_size) = filters.min_size
        && file.size < min_size
    {
        return false;
    }
    if let Some(max_size) = filters.max_size
        && file.size > max_size
    {
        return false;
    }
    true
}
