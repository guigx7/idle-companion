//! Generic, polite crawler for public knowledge sources.
//!
//! Which pages matter and how to read them is decided by the game's [`KnowledgeProvider`].

use idle_core::*;
use std::sync::Arc;
use std::sync::atomic::{AtomicU32, Ordering};
use std::time::Duration;

const USER_AGENT: &str = concat!(
    "IdleCompanion/",
    env!("CARGO_PKG_VERSION"),
    " (desktop app)"
);
const CONCURRENCY: usize = 3;
const DELAY: Duration = Duration::from_millis(150);
const MAX_PAGE_BYTES: usize = 3 * 1024 * 1024;
const MAX_PAGES: usize = 3_000;

#[derive(Debug, thiserror::Error)]
pub enum KnowledgeError {
    #[error("network error: {0}")]
    Http(#[from] reqwest::Error),
    #[error("{0} is outside the allowed host")]
    Forbidden(String),
    #[error("the source's robots.txt disallows {0}")]
    Robots(String),
    #[error("page too large: {0}")]
    TooLarge(String),
    #[error("unexpected source content: {0}")]
    Schema(String),
    #[error(transparent)]
    Game(#[from] GameError),
}

pub struct Collected {
    pub set: KnowledgeSet,
    pub coverage: KnowledgeCoverage,
}

struct Fetcher {
    client: reqwest::Client,
    host: String,
    disallowed: Vec<String>,
}

impl Fetcher {
    async fn new(host: &str) -> Result<Self, KnowledgeError> {
        let own_host = host.to_owned();
        let client = reqwest::Client::builder()
            .user_agent(USER_AGENT)
            .timeout(Duration::from_secs(20))
            .https_only(true)
            .redirect(reqwest::redirect::Policy::custom(move |attempt| {
                if attempt.url().host_str() == Some(&own_host) && attempt.previous().len() < 4 {
                    attempt.follow()
                } else {
                    attempt.stop()
                }
            }))
            .build()?;
        let mut fetcher = Self {
            client,
            host: host.to_owned(),
            disallowed: vec![],
        };
        let robots = fetcher
            .get(&format!("https://{host}/robots.txt"))
            .await
            .unwrap_or_default();
        fetcher.disallowed = disallowed_paths(&robots);
        Ok(fetcher)
    }

    async fn get(&self, url: &str) -> Result<String, KnowledgeError> {
        let body = self.get_bytes(url).await?;
        Ok(String::from_utf8_lossy(&body).into_owned())
    }

    async fn get_bytes(&self, url: &str) -> Result<Vec<u8>, KnowledgeError> {
        let path =
            path_on_host(url, &self.host).ok_or_else(|| KnowledgeError::Forbidden(url.into()))?;
        if self.disallowed.iter().any(|d| path.starts_with(d)) {
            return Err(KnowledgeError::Robots(url.into()));
        }
        let mut response = self.client.get(url).send().await?.error_for_status()?;
        let mut body = Vec::new();
        while let Some(chunk) = response.chunk().await? {
            if body.len() + chunk.len() > MAX_PAGE_BYTES {
                return Err(KnowledgeError::TooLarge(url.into()));
            }
            body.extend_from_slice(&chunk);
        }
        Ok(body)
    }

    async fn get_with_retry(&self, url: &str) -> Result<String, KnowledgeError> {
        let mut wait = Duration::from_millis(800);
        for _ in 0..2 {
            match self.get(url).await {
                Err(KnowledgeError::Http(error)) => {
                    tracing::debug!(%error, "retrying page");
                    tokio::time::sleep(wait).await;
                    wait *= 3;
                }
                other => return other,
            }
        }
        self.get(url).await
    }
}

fn path_on_host<'a>(url: &'a str, host: &str) -> Option<&'a str> {
    let rest = url.strip_prefix("https://")?.strip_prefix(host)?;
    match rest {
        "" => Some("/"),
        _ => rest.starts_with('/').then_some(rest),
    }
}

/// Rules that apply to every agent.
fn disallowed_paths(robots: &str) -> Vec<String> {
    let mut applies = false;
    let mut out = vec![];
    for line in robots.lines() {
        let line = line.split('#').next().unwrap_or_default();
        let Some((key, value)) = line.split_once(':') else {
            continue;
        };
        let value = value.trim();
        match key.trim().to_ascii_lowercase().as_str() {
            "user-agent" => applies = value == "*",
            "disallow" if applies && !value.is_empty() => out.push(value.to_owned()),
            _ => {}
        }
    }
    out
}

fn sitemap_locations(xml: &str) -> Vec<String> {
    xml.split("<loc>")
        .skip(1)
        .filter_map(|part| part.split("</loc>").next())
        .map(|url| url.trim().replace("&amp;", "&"))
        .collect()
}

/// Downloads and parses a complete ruleset. Any missing page fails the whole run, so callers can
/// keep the previous version untouched.
pub async fn collect(
    provider: &dyn KnowledgeProvider,
    progress: impl Fn(u32, u32) + Send + Sync + 'static,
) -> Result<Collected, KnowledgeError> {
    let host = provider.host().to_owned();
    let fetcher = Arc::new(Fetcher::new(&host).await?);
    let sitemap = fetcher.get_with_retry(provider.sitemap_url()).await?;
    let mut urls: Vec<String> = sitemap_locations(&sitemap)
        .into_iter()
        .filter(|url| path_on_host(url, &host).is_some_and(|p| provider.wants(p)))
        .collect();
    urls.sort();
    urls.dedup();
    if urls.is_empty() || urls.len() > MAX_PAGES {
        return Err(KnowledgeError::Schema(format!(
            "sitemap lists {} usable pages",
            urls.len()
        )));
    }

    let total = urls.len() as u32;
    let done = Arc::new(AtomicU32::new(0));
    let progress = Arc::new(progress);
    let queue = Arc::new(tokio::sync::Mutex::new(urls.into_iter()));
    let mut workers = tokio::task::JoinSet::new();
    for _ in 0..CONCURRENCY {
        let (fetcher, queue, done, progress) = (
            fetcher.clone(),
            queue.clone(),
            done.clone(),
            progress.clone(),
        );
        workers.spawn(async move {
            let mut pages = vec![];
            loop {
                let Some(url) = queue.lock().await.next() else {
                    return Ok::<_, KnowledgeError>(pages);
                };
                let body = fetcher.get_with_retry(&url).await?;
                pages.push(SourcePage { url, body });
                progress(done.fetch_add(1, Ordering::Relaxed) + 1, total);
                tokio::time::sleep(DELAY).await;
            }
        });
    }
    let mut pages = vec![];
    while let Some(joined) = workers.join_next().await {
        // Dropping the JoinSet on error aborts the remaining workers.
        pages.extend(joined.map_err(|e| KnowledgeError::Schema(e.to_string()))??);
    }
    pages.sort_by(|a, b| a.url.cmp(&b.url));

    let build = provider.build(&pages)?;
    let mut digest_parts = vec![];
    for entity in &build.entities {
        digest_parts.push(format!("{}/{}:{}", entity.kind, entity.id, entity.data));
    }
    let refs: Vec<&str> = digest_parts.iter().map(String::as_str).collect();
    Ok(Collected {
        set: KnowledgeSet {
            version: stable_id(&refs)[..12].to_owned(),
            collected_at: now_ms(),
            entities: build.entities,
        },
        coverage: build.coverage,
    })
}

const PNG: &[u8] = b"\x89PNG\r\n\x1a\n";

/// Fetches pictures one by one from the same host, under the same rules as pages.
#[derive(Default)]
pub struct Pictures {
    fetcher: tokio::sync::Mutex<Option<Fetcher>>,
}

impl Pictures {
    pub async fn download(&self, host: &str, url: &str) -> Result<Vec<u8>, KnowledgeError> {
        // Holding the lock keeps downloads sequential, which is polite and plenty for icons.
        let mut slot = self.fetcher.lock().await;
        let fetcher = match slot.take() {
            Some(fetcher) if fetcher.host == host => slot.insert(fetcher),
            _ => slot.insert(Fetcher::new(host).await?),
        };
        let bytes = fetcher.get_bytes(url).await?;
        if !is_png(&bytes) {
            return Err(KnowledgeError::Schema(format!("{url} is not a PNG")));
        }
        Ok(bytes)
    }
}

fn is_png(bytes: &[u8]) -> bool {
    bytes.starts_with(PNG)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn only_png_files_are_accepted_as_pictures() {
        assert!(is_png(b"\x89PNG\r\n\x1a\nrest"));
        assert!(!is_png(b"<html>"));
    }

    #[test]
    fn only_the_exact_host_is_reachable() {
        assert_eq!(path_on_host("https://w.test/a", "w.test"), Some("/a"));
        assert_eq!(path_on_host("https://w.test.evil.com/a", "w.test"), None);
        assert_eq!(path_on_host("http://w.test/a", "w.test"), None);
        assert_eq!(path_on_host("https://w.test@evil.com/", "w.test"), None);
    }

    #[test]
    fn robots_rules_for_all_agents_are_read() {
        let robots =
            "User-agent: x\nDisallow: /x\nUser-agent: *\nAllow: /\nDisallow: /private # no";
        assert_eq!(disallowed_paths(robots), ["/private"]);
    }

    #[test]
    fn sitemap_is_parsed() {
        let xml = "<urlset><url><loc>https://w.test/a</loc></url><url><loc> https://w.test/b </loc></url></urlset>";
        assert_eq!(
            sitemap_locations(xml),
            ["https://w.test/a", "https://w.test/b"]
        );
    }
}
