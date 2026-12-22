use crate::cache::CacheKind;
use crate::error::MetadataError;
use crate::http::HttpClient;
use crate::model::Release;
use crate::provider::{MetadataProvider, ProviderCapabilities};
use crate::providers::{normalize_date, normalized_search_query, truncate_text};
use async_trait::async_trait;
use roxmltree::{Document, Node};
use std::sync::{Arc, RwLock};

pub const DEFAULT_BASE_URL: &str = "";

const MAX_FEEDS: usize = 32;
const MAX_ITEMS_PER_FEED: usize = 100;
const MAX_TEXT_CHARS: usize = 512;
const MAX_URL_CHARS: usize = 2048;

pub struct FeedsProvider {
    http: Arc<HttpClient>,
    feed_urls: Arc<RwLock<Vec<String>>>,
}

fn clean_feed_urls(feed_urls: Vec<String>) -> Vec<String> {
    feed_urls
        .into_iter()
        .map(|url| url.trim().to_string())
        .filter(|url| !url.is_empty())
        .take(MAX_FEEDS)
        .collect()
}

impl FeedsProvider {
    pub const DEFAULT_BASE_URL: &str = DEFAULT_BASE_URL;

    pub fn new(http: Arc<HttpClient>, feed_urls: Vec<String>) -> Self {
        Self {
            http,
            feed_urls: Arc::new(RwLock::new(clean_feed_urls(feed_urls))),
        }
    }

    pub fn with_shared_urls(http: Arc<HttpClient>, feed_urls: Arc<RwLock<Vec<String>>>) -> Self {
        Self { http, feed_urls }
    }
}

struct FeedItem {
    title: String,
    link: Option<String>,
    id: Option<String>,
    author: Option<String>,
    date: Option<String>,
    genre: Option<String>,
    preview_url: Option<String>,
}

fn clean_url(value: &str) -> Option<String> {
    let trimmed = value.trim();
    if trimmed.is_empty() || trimmed.chars().count() > MAX_URL_CHARS {
        return None;
    }
    Some(trimmed.to_string())
}

fn capped_text(value: String, max_chars: usize) -> Option<String> {
    let trimmed = value.trim();
    if trimmed.is_empty() {
        return None;
    }
    Some(truncate_text(trimmed, max_chars))
}

fn child_element<'a, 'input>(node: Node<'a, 'input>, name: &str) -> Option<Node<'a, 'input>> {
    node.children()
        .find(|child| child.is_element() && child.tag_name().name() == name)
}

fn child_text(node: Node<'_, '_>, name: &str) -> Option<String> {
    child_element(node, name)
        .and_then(|child| child.text())
        .map(|text| text.trim().to_string())
        .filter(|text| !text.is_empty())
}

fn into_release(item: FeedItem, feed_title: Option<&str>) -> Release {
    let artist = item.author.unwrap_or_else(|| {
        feed_title
            .map(|title| truncate_text(title, MAX_TEXT_CHARS))
            .unwrap_or_else(|| "Unknown".to_string())
    });
    let id = item
        .id
        .or_else(|| item.link.clone())
        .unwrap_or_else(|| item.title.clone());
    let search_query = truncate_text(
        &normalized_search_query(&artist, &item.title),
        MAX_TEXT_CHARS,
    );
    Release {
        id,
        title: item.title,
        artist,
        label: None,
        release_date: item.date,
        genre: item.genre,
        source: "feeds".to_string(),
        cover: None,
        store_url: item.link,
        preview_url: item.preview_url,
        search_query,
    }
}

fn parse_rss_item(item: Node<'_, '_>, feed_title: Option<&str>) -> Option<Release> {
    let title = child_text(item, "title").map(|value| truncate_text(&value, MAX_TEXT_CHARS))?;
    let link = child_text(item, "link").and_then(|value| clean_url(&value));
    let id = child_text(item, "guid").and_then(|value| capped_text(value, MAX_TEXT_CHARS));
    let date = child_text(item, "pubDate").and_then(|value| normalize_date(&value));
    let author = child_text(item, "author")
        .or_else(|| child_text(item, "creator"))
        .and_then(|value| capped_text(value, MAX_TEXT_CHARS));
    let genre = child_text(item, "category").and_then(|value| capped_text(value, MAX_TEXT_CHARS));
    let preview_url = child_element(item, "enclosure")
        .and_then(|enclosure| enclosure.attribute("url"))
        .and_then(clean_url);
    Some(into_release(
        FeedItem {
            title,
            link,
            id,
            author,
            date,
            genre,
            preview_url,
        },
        feed_title,
    ))
}

fn parse_rss_channel(channel: Node<'_, '_>) -> Vec<Release> {
    let feed_title = child_text(channel, "title")
        .map(|value| truncate_text(&value, MAX_TEXT_CHARS))
        .filter(|value| !value.is_empty());
    channel
        .children()
        .filter(|child| child.is_element() && child.tag_name().name() == "item")
        .take(MAX_ITEMS_PER_FEED)
        .filter_map(|item| parse_rss_item(item, feed_title.as_deref()))
        .collect()
}

fn parse_rss(root: Node<'_, '_>) -> Result<Vec<Release>, MetadataError> {
    let channel = child_element(root, "channel")
        .ok_or_else(|| MetadataError::InvalidInput("rss feed missing channel".to_string()))?;
    Ok(parse_rss_channel(channel))
}

fn atom_links(entry: Node<'_, '_>) -> (Option<String>, Option<String>) {
    let mut alternate = None;
    let mut first = None;
    let mut enclosure = None;
    for link in entry
        .children()
        .filter(|child| child.is_element() && child.tag_name().name() == "link")
    {
        let Some(href) = link.attribute("href").and_then(clean_url) else {
            continue;
        };
        let rel = link.attribute("rel").unwrap_or("alternate");
        if rel.eq_ignore_ascii_case("enclosure") {
            if enclosure.is_none() {
                enclosure = Some(href);
            }
            continue;
        }
        if rel.eq_ignore_ascii_case("alternate") && alternate.is_none() {
            alternate = Some(href.clone());
        }
        if first.is_none() {
            first = Some(href);
        }
    }
    (alternate.or(first), enclosure)
}

fn atom_author(entry: Node<'_, '_>) -> Option<String> {
    child_element(entry, "author").and_then(|author| child_text(author, "name"))
}

fn atom_category(entry: Node<'_, '_>) -> Option<String> {
    let category = child_element(entry, "category")?;
    if let Some(term) = category
        .attribute("term")
        .map(str::trim)
        .filter(|value| !value.is_empty())
    {
        return Some(term.to_string());
    }
    if let Some(label) = category
        .attribute("label")
        .map(str::trim)
        .filter(|value| !value.is_empty())
    {
        return Some(label.to_string());
    }
    category
        .text()
        .map(str::trim)
        .filter(|value| !value.is_empty())
        .map(ToOwned::to_owned)
}

fn parse_atom_entry(entry: Node<'_, '_>, feed_title: Option<&str>) -> Option<Release> {
    let title = child_text(entry, "title").map(|value| truncate_text(&value, MAX_TEXT_CHARS))?;
    let (link, enclosure) = atom_links(entry);
    let date = child_text(entry, "updated")
        .or_else(|| child_text(entry, "published"))
        .and_then(|value| normalize_date(&value));
    let id = child_text(entry, "id").and_then(|value| capped_text(value, MAX_TEXT_CHARS));
    let author = atom_author(entry).and_then(|value| capped_text(value, MAX_TEXT_CHARS));
    let genre = atom_category(entry).and_then(|value| capped_text(value, MAX_TEXT_CHARS));
    Some(into_release(
        FeedItem {
            title,
            link,
            id,
            author,
            date,
            genre,
            preview_url: enclosure,
        },
        feed_title,
    ))
}

fn parse_atom(root: Node<'_, '_>) -> Vec<Release> {
    let feed_title = child_text(root, "title")
        .map(|value| truncate_text(&value, MAX_TEXT_CHARS))
        .filter(|value| !value.is_empty());
    root.children()
        .filter(|child| child.is_element() && child.tag_name().name() == "entry")
        .take(MAX_ITEMS_PER_FEED)
        .filter_map(|entry| parse_atom_entry(entry, feed_title.as_deref()))
        .collect()
}

fn parse_feed(root: Node<'_, '_>) -> Result<Vec<Release>, MetadataError> {
    match root.tag_name().name() {
        "rss" => parse_rss(root),
        "channel" => Ok(parse_rss_channel(root)),
        "feed" => Ok(parse_atom(root)),
        _ => Err(MetadataError::InvalidInput(
            "unsupported feed format".to_string(),
        )),
    }
}

#[async_trait]
impl MetadataProvider for FeedsProvider {
    fn id(&self) -> &'static str {
        "feeds"
    }

    fn capabilities(&self) -> ProviderCapabilities {
        ProviderCapabilities {
            search_track: false,
            cover: false,
            preview_url: false,
            genres: false,
            new_releases: true,
            artist_releases: false,
            artist_releases_by_id: false,
            label_releases: false,
            bpm: false,
        }
    }

    async fn new_releases(&self, limit: usize) -> Result<Vec<Release>, MetadataError> {
        if limit == 0 {
            return Ok(Vec::new());
        }
        let feed_urls = {
            let guard = match self.feed_urls.read() {
                Ok(guard) => guard,
                Err(poisoned) => poisoned.into_inner(),
            };
            clean_feed_urls(guard.clone())
        };
        let mut releases = Vec::new();
        for feed_url in &feed_urls {
            if releases.len() >= limit {
                break;
            }
            let bytes = self
                .http
                .get_bytes(self.id(), feed_url, CacheKind::News)
                .await?;
            let text = std::str::from_utf8(&bytes).map_err(|error| {
                MetadataError::InvalidInput(format!("feed is not utf-8: {error}"))
            })?;
            let document = Document::parse(text).map_err(|error| {
                MetadataError::InvalidInput(format!("invalid feed xml: {error}"))
            })?;
            let items = parse_feed(document.root_element())?;
            let remaining = limit.saturating_sub(releases.len());
            releases.extend(items.into_iter().take(remaining));
        }
        Ok(releases)
    }
}
