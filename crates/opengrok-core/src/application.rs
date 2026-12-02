// SPDX-License-Identifier: GPL-3.0-or-later
// Copyright (C) 2026 Maxim Krutovercev (RD2W) <mkrutovercev@yandex.ru>

//! Application service layer.
//!
//! [`OpengrokService`] orchestrates repository calls with caching,
//! rate-limiting, and result formatting. It is generic over the
//! repository implementation (`R: OpengrokRepository`) so that
//! tests can inject a mock.

use std::sync::Arc;
use std::time::Duration;

use crate::domain::*;
use crate::infrastructure::cache::MemoryCache;
use crate::infrastructure::format::{FormatterConfig, ResultFormatter};
use crate::infrastructure::rate_limit::TokenBucket;

// ---------------------------------------------------------------------------
// Service configuration
// ---------------------------------------------------------------------------

/// Configuration for [`OpengrokService`].
#[derive(Debug, Clone)]
pub struct ServiceConfig {
    /// Whether to strip HTML tags from search result lines.
    pub strip_html: bool,
    /// Cap for `max_hits_per_file` on search requests.
    pub max_hits_per_file: u32,
    /// Default `max_results` for search requests.
    pub default_max_results: u32,
}

impl Default for ServiceConfig {
    fn default() -> Self {
        Self {
            strip_html: true,
            max_hits_per_file: 10,
            default_max_results: 25,
        }
    }
}

// ---------------------------------------------------------------------------
// Readiness
// ---------------------------------------------------------------------------

/// Structured readiness snapshot for the OpenGrok backend.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Readiness {
    /// Whether the OpenGrok web application answered the ping endpoint.
    pub reachable: bool,
    /// OpenGrok version, when the ping succeeded and the version call worked.
    pub version: Option<String>,
    /// Last index time, when the ping succeeded and the call worked.
    pub index_time: Option<String>,
}

impl Readiness {
    /// Creates a snapshot for an unreachable backend.
    #[must_use]
    pub fn unreachable() -> Self {
        Self {
            reachable: false,
            version: None,
            index_time: None,
        }
    }
}

// ---------------------------------------------------------------------------
// Service
// ---------------------------------------------------------------------------

/// Application service that orchestrates repository calls with
/// caching, rate-limiting, and result formatting.
#[derive(Debug)]
pub struct OpengrokService<R: OpengrokRepository> {
    repo: Arc<R>,
    cache: Option<MemoryCache<String, String>>,
    rate_limiter: Option<TokenBucket>,
    formatter: ResultFormatter,
    config: ServiceConfig,
}

// Manual Clone (avoiding R: Clone bound — Arc<R> is always Clone)
impl<R: OpengrokRepository> Clone for OpengrokService<R> {
    fn clone(&self) -> Self {
        Self {
            repo: self.repo.clone(),
            cache: self.cache.clone(),
            rate_limiter: self.rate_limiter.clone(),
            formatter: self.formatter.clone(),
            config: self.config.clone(),
        }
    }
}

impl<R: OpengrokRepository> OpengrokService<R> {
    /// Creates a new service wrapping the given repository.
    #[must_use]
    pub fn new(repo: R, config: ServiceConfig) -> Self {
        Self {
            repo: Arc::new(repo),
            cache: None,
            rate_limiter: None,
            formatter: ResultFormatter::new(FormatterConfig {
                strip_html: config.strip_html,
                ..Default::default()
            }),
            config,
        }
    }

    /// Creates a new service from an existing `Arc<R>`.
    #[must_use]
    pub fn from_arc(repo: Arc<R>, config: ServiceConfig) -> Self {
        Self {
            repo,
            cache: None,
            rate_limiter: None,
            formatter: ResultFormatter::new(FormatterConfig {
                strip_html: config.strip_html,
                ..Default::default()
            }),
            config,
        }
    }

    /// Returns the repository reference (for testing).
    #[must_use]
    pub fn repo(&self) -> &R {
        &self.repo
    }

    /// Enables caching with the given TTL and maximum entry count.
    #[must_use]
    pub fn with_cache(mut self, ttl: Duration, max_entries: usize) -> Self {
        self.cache = Some(MemoryCache::new(ttl, max_entries));
        self
    }

    /// Enables rate limiting with the given sustained rate and burst.
    #[must_use]
    pub fn with_rate_limit(mut self, requests_per_second: u32, burst: u32) -> Self {
        self.rate_limiter = Some(TokenBucket::new(requests_per_second, burst));
        self
    }

    // -- Search -------------------------------------------------------------

    /// Performs a search, with optional caching and rate-limiting.
    pub async fn search(&self, req: SearchRequest) -> Result<String, DomainError> {
        if !req.has_query() {
            return Err(DomainError::EmptyQuery);
        }

        let req = req.with_defaults(
            self.config.max_hits_per_file,
            self.config.default_max_results,
        );

        // Cache key: serialized request
        let cache_key = if self.cache.is_some() {
            Some(self.search_cache_key(&req))
        } else {
            None
        };

        // Check cache
        if let Some(ref cache) = self.cache
            && let Some(ref key) = cache_key
            && let Some(cached) = cache.get(key)
        {
            return Ok(cached);
        }

        // Rate limit
        if let Some(ref rl) = self.rate_limiter {
            rl.acquire().await?;
        }

        // Execute
        let results = self.repo.search(&req).await?;
        let formatted = self.formatter.format_search(&results);

        // Store in cache
        if let Some(ref cache) = self.cache
            && let Some(ref key) = cache_key
        {
            cache.insert(key.clone(), formatted.clone());
        }

        Ok(formatted)
    }

    /// Performs autocomplete suggestions.
    pub async fn suggest(&self, req: SuggestRequest) -> Result<String, DomainError> {
        if let Some(ref rl) = self.rate_limiter {
            rl.acquire().await?;
        }
        let suggestions = self.repo.suggest(&req).await?;
        Ok(self.formatter.format_suggestions(&suggestions))
    }

    /// Retrieves raw file content (not cached — files are large).
    pub async fn get_file_content(
        &self,
        project: &str,
        path: &str,
    ) -> Result<FileContent, DomainError> {
        if let Some(ref rl) = self.rate_limiter {
            rl.acquire().await?;
        }
        self.repo.get_file_content(project, path).await
    }

    /// Retrieves definitions within a file.
    pub async fn get_file_definitions(&self, path: &str) -> Result<String, DomainError> {
        if let Some(ref rl) = self.rate_limiter {
            rl.acquire().await?;
        }
        let defs = self.repo.get_file_definitions(path).await?;
        Ok(self.formatter.format_definitions(&defs))
    }

    /// Retrieves file genre.
    pub async fn get_file_genre(&self, path: &str) -> Result<FileGenre, DomainError> {
        if let Some(ref rl) = self.rate_limiter {
            rl.acquire().await?;
        }
        self.repo.get_file_genre(path).await
    }

    /// Lists directory contents.
    pub async fn list_directory(&self, path: &str) -> Result<String, DomainError> {
        if let Some(ref rl) = self.rate_limiter {
            rl.acquire().await?;
        }
        let entries = self.repo.list_directory(path).await?;
        Ok(self.formatter.format_directory(&entries))
    }

    /// Lists indexed projects.
    pub async fn list_indexed_projects(&self) -> Result<String, DomainError> {
        if let Some(ref rl) = self.rate_limiter {
            rl.acquire().await?;
        }
        let projects = self.repo.list_indexed_projects().await?;
        Ok(self.formatter.format_projects(&projects))
    }

    /// Lists all configured projects.
    pub async fn list_all_projects(&self) -> Result<String, DomainError> {
        if let Some(ref rl) = self.rate_limiter {
            rl.acquire().await?;
        }
        let projects = self.repo.list_all_projects().await?;
        Ok(self.formatter.format_projects(&projects))
    }

    /// Retrieves file history.
    pub async fn get_history(&self, req: HistoryRequest) -> Result<String, DomainError> {
        if let Some(ref rl) = self.rate_limiter {
            rl.acquire().await?;
        }
        let history = self.repo.get_history(&req).await?;
        Ok(self.formatter.format_history(&history))
    }

    /// Retrieves file annotation (blame).
    pub async fn get_annotation(&self, path: &str) -> Result<String, DomainError> {
        if let Some(ref rl) = self.rate_limiter {
            rl.acquire().await?;
        }
        let entries = self.repo.get_annotation(path).await?;
        Ok(self.formatter.format_annotation(&entries))
    }

    /// Lists all configured project groups.
    pub async fn list_groups(&self) -> Result<String, DomainError> {
        if let Some(ref rl) = self.rate_limiter {
            rl.acquire().await?;
        }
        let groups = self.repo.list_groups().await?;
        Ok(self.formatter.format_simple_list("group", &groups))
    }

    /// Lists projects within a group (including subgroups).
    pub async fn get_group_projects(&self, group: &str) -> Result<String, DomainError> {
        if let Some(ref rl) = self.rate_limiter {
            rl.acquire().await?;
        }
        let projects = self.repo.get_group_projects(group).await?;
        Ok(self.formatter.format_simple_list("project", &projects))
    }

    /// Lists repository paths for a project.
    pub async fn list_project_repos(&self, project: &str) -> Result<String, DomainError> {
        if let Some(ref rl) = self.rate_limiter {
            rl.acquire().await?;
        }
        let repos = self.repo.list_project_repos(project).await?;
        Ok(self.formatter.format_simple_list("repository", &repos))
    }

    /// Gets a per-project property value.
    pub async fn get_project_property(
        &self,
        project: &str,
        name: &str,
    ) -> Result<String, DomainError> {
        if let Some(ref rl) = self.rate_limiter {
            rl.acquire().await?;
        }
        let value = self.repo.get_project_property(project, name).await?;
        Ok(format!("{name} = {value}\n"))
    }

    /// Gets a repository property value.
    pub async fn get_repo_property(
        &self,
        field: &str,
        repository: &str,
    ) -> Result<String, DomainError> {
        if let Some(ref rl) = self.rate_limiter {
            rl.acquire().await?;
        }
        let value = self.repo.get_repo_property(field, repository).await?;
        Ok(format!("{field} = {value}\n"))
    }

    /// Gets suggester configuration.
    pub async fn get_suggest_config(&self) -> Result<String, DomainError> {
        if let Some(ref rl) = self.rate_limiter {
            rl.acquire().await?;
        }
        let config = self.repo.get_suggest_config().await?;
        Ok(self.formatter.format_suggest_config(&config))
    }

    /// Gets OpenGrok version string.
    pub async fn get_opengrok_version(&self) -> Result<String, DomainError> {
        if let Some(ref rl) = self.rate_limiter {
            rl.acquire().await?;
        }
        let version = self.repo.get_opengrok_version().await?;
        Ok(format!("OpenGrok version: {version}\n"))
    }

    /// Gets the time of the last index run.
    pub async fn get_index_time(&self) -> Result<String, DomainError> {
        if let Some(ref rl) = self.rate_limiter {
            rl.acquire().await?;
        }
        let time = self.repo.get_index_time().await?;
        Ok(format!("Last index time: {time}\n"))
    }

    /// Checks whether OpenGrok webapp is alive.
    pub async fn health_check(&self) -> Result<String, DomainError> {
        if let Some(ref rl) = self.rate_limiter {
            rl.acquire().await?;
        }
        let alive = self.repo.health_check().await?;
        Ok(format!(
            "OpenGrok is {}\n",
            if alive { "alive" } else { "unreachable" }
        ))
    }

    /// Returns a structured readiness snapshot for the OpenGrok backend.
    ///
    /// The probe bypasses caching and rate limiting so that probe frequency
    /// cannot consume the tool-call budget. The ping gets the full `budget`;
    /// version and index time share whatever remains. Metadata failures only
    /// null the affected field because the ping already proved reachability.
    pub async fn readiness(&self, budget: Duration) -> Readiness {
        let started = std::time::Instant::now();

        match tokio::time::timeout(budget, self.repo.health_check()).await {
            Ok(Ok(true)) => {}
            Ok(Ok(false)) => return Readiness::unreachable(),
            Ok(Err(error)) => {
                tracing::warn!(%error, "readiness: OpenGrok ping failed");
                return Readiness::unreachable();
            }
            Err(_) => {
                tracing::warn!(
                    timeout_secs = budget.as_secs_f64(),
                    "readiness: OpenGrok ping timed out"
                );
                return Readiness::unreachable();
            }
        }

        let remaining = budget.saturating_sub(started.elapsed());
        let (version, index_time) = tokio::join!(
            tokio::time::timeout(remaining, self.repo.get_opengrok_version()),
            tokio::time::timeout(remaining, self.repo.get_index_time()),
        );

        Readiness {
            reachable: true,
            version: metadata_field(version, "version"),
            index_time: metadata_field(index_time, "index time"),
        }
    }

    // -- Helpers ------------------------------------------------------------

    fn search_cache_key(&self, req: &SearchRequest) -> String {
        format!(
            "search|f={:?}|d={:?}|s={:?}|p={:?}|h={:?}|t={:?}|pr={:?}|mr={:?}|srt={:?}|st={:?}|mh={:?}",
            req.full,
            req.def,
            req.symbol,
            req.path,
            req.hist,
            req.file_type,
            req.projects,
            req.max_results,
            req.sort,
            req.start,
            req.max_hits_per_file
        )
    }
}

/// Converts one readiness metadata probe into an optional value.
fn metadata_field(
    result: Result<Result<String, DomainError>, tokio::time::error::Elapsed>,
    field: &str,
) -> Option<String> {
    match result {
        Ok(Ok(value)) => Some(value),
        Ok(Err(error)) => {
            tracing::warn!(%error, field, "readiness: OpenGrok metadata call failed");
            None
        }
        Err(_) => {
            tracing::warn!(field, "readiness: OpenGrok metadata call timed out");
            None
        }
    }
}

// ---------------------------------------------------------------------------
// Tests
// ---------------------------------------------------------------------------

#[cfg(test)]
mod tests {
    use super::*;

    fn test_service() -> (
        OpengrokService<MockOpengrokRepository>,
        Arc<MockOpengrokRepository>,
    ) {
        let repo = Arc::new(MockOpengrokRepository::new());
        let service = OpengrokService::from_arc(repo.clone(), ServiceConfig::default());
        (service, repo)
    }

    fn make_hit(line_number: u32, line: &str) -> SearchHit {
        SearchHit {
            line_number: LineNumber(line_number),
            line: line.into(),
            tag: "test".into(),
        }
    }

    // -- Search -------------------------------------------------------------

    #[tokio::test]
    async fn search_returns_formatted_results() {
        let (svc, repo) = test_service();
        repo.push_ok_search(SearchResults {
            result_count: 1,
            start_document: 0,
            end_document: 0,
            duration_ms: 5,
            hits_by_file: vec![FileHits {
                path: "/test.rs".into(),
                hits: vec![make_hit(1, "hello world")],
            }],
        });

        let req = SearchRequest {
            full: Some("hello".into()),
            ..Default::default()
        };
        let result = svc.search(req).await.unwrap();
        assert!(result.contains("Found 1 result(s)"));
        assert!(result.contains("/test.rs"));
        assert!(result.contains("hello world"));
    }

    #[tokio::test]
    async fn search_empty_query_returns_error() {
        let (svc, _repo) = test_service();
        let result = svc.search(SearchRequest::default()).await;
        assert!(matches!(result, Err(DomainError::EmptyQuery)));
    }

    #[tokio::test]
    async fn search_caches_results() {
        let (svc, repo) = test_service();
        let svc = svc.with_cache(Duration::from_secs(60), 100);

        repo.push_ok_search(SearchResults {
            result_count: 1,
            start_document: 0,
            end_document: 0,
            duration_ms: 5,
            hits_by_file: vec![FileHits {
                path: "/a.rs".into(),
                hits: vec![make_hit(1, "cached")],
            }],
        });

        let req = SearchRequest {
            full: Some("cached".into()),
            ..Default::default()
        };

        // First call: hits the repo
        let r1 = svc.search(req.clone()).await.unwrap();
        assert!(r1.contains("cached"));
        assert_eq!(repo.search_call_count(), 1);

        // Second call: should hit cache (no additional repo calls)
        let r2 = svc.search(req).await.unwrap();
        assert!(r2.contains("cached"));
        assert_eq!(repo.search_call_count(), 1, "should have used cache");
    }

    // -- File content -------------------------------------------------------

    #[tokio::test]
    async fn get_file_content_returns_raw_text() {
        let (svc, repo) = test_service();
        repo.push_file_content(Ok(FileContent {
            path: "/proj/main.rs".into(),
            text: "fn main() {}".into(),
        }));

        let result = svc.get_file_content("proj", "main.rs").await.unwrap();
        assert_eq!(result.text, "fn main() {}");
    }

    // -- Definitions --------------------------------------------------------

    #[tokio::test]
    async fn get_file_definitions_returns_formatted() {
        let (svc, repo) = test_service();
        repo.push_file_defs(Ok(vec![FileDefinition {
            def_type: "function".into(),
            signature: "fn foo()".into(),
            text: "pub fn foo()".into(),
            symbol: "foo".into(),
            line_start: 1,
            line_end: 3,
            line: 1,
            namespace: None,
        }]));

        let result = svc.get_file_definitions("/proj/main.rs").await.unwrap();
        assert!(result.contains("foo"));
        assert!(result.contains("fn foo()"));
    }

    // -- Projects -----------------------------------------------------------

    #[tokio::test]
    async fn list_indexed_projects_returns_formatted() {
        let (svc, repo) = test_service();
        repo.set_indexed_projects(vec!["p1".into(), "p2".into()]);

        let result = svc.list_indexed_projects().await.unwrap();
        assert!(result.contains("Found 2 project(s)"));
        assert!(result.contains("p1"));
        assert!(result.contains("p2"));
    }

    // -- History ------------------------------------------------------------

    #[tokio::test]
    async fn get_history_returns_formatted() {
        let (svc, repo) = test_service();
        repo.push_history(Ok(HistoryResponse {
            entries: vec![HistoryEntry {
                revision: "abc".into(),
                author: "dev".into(),
                date: 0,
                message: "init".into(),
                tags: vec![],
                files: vec![],
            }],
            start: 0,
            count: 1,
            total: 1,
        }));

        let req = HistoryRequest {
            path: "/main.rs".into(),
            start: None,
            max: None,
            with_files: None,
        };
        let result = svc.get_history(req).await.unwrap();
        assert!(result.contains("abc"));
        assert!(result.contains("dev"));
    }

    // -- Annotation ---------------------------------------------------------

    #[tokio::test]
    async fn get_annotation_returns_formatted() {
        let (svc, repo) = test_service();
        repo.push_annotation(Ok(vec![AnnotationEntry {
            revision: "def".into(),
            author: "dev2".into(),
            description: "fix".into(),
            version: "1".into(),
        }]));

        let result = svc.get_annotation("/main.rs").await.unwrap();
        assert!(result.contains("def"));
        assert!(result.contains("dev2"));
    }

    // -- Rate limiting ------------------------------------------------------

    #[tokio::test]
    async fn rate_limiter_allows_within_limit() {
        let (svc, repo) = test_service();
        let svc = svc.with_rate_limit(1000, 500);

        repo.push_ok_search(SearchResults {
            result_count: 0,
            start_document: 0,
            end_document: 0,
            duration_ms: 0,
            hits_by_file: vec![],
        });

        let req = SearchRequest {
            full: Some("x".into()),
            ..Default::default()
        };
        let result = svc.search(req).await;
        assert!(result.is_ok());
    }

    // -- New endpoints: groups -----------------------------------------------

    #[tokio::test]
    async fn list_groups_returns_formatted() {
        let (svc, repo) = test_service();
        repo.set_groups(vec!["g1".into(), "g2".into()]);

        let result = svc.list_groups().await.unwrap();
        assert!(result.contains("Found 2 group(s)"));
        assert!(result.contains("g1"));
        assert!(result.contains("g2"));
    }

    #[tokio::test]
    async fn get_group_projects_returns_formatted() {
        let (svc, repo) = test_service();
        repo.push_group_projects(Ok(vec!["p1".into(), "p2".into()]));

        let result = svc.get_group_projects("mygroup").await.unwrap();
        assert!(result.contains("Found 2 project(s)"));
        assert!(result.contains("p1"));
    }

    #[tokio::test]
    async fn list_project_repos_returns_formatted() {
        let (svc, repo) = test_service();
        repo.push_project_repos(Ok(vec!["/repo.git".into()]));

        let result = svc.list_project_repos("proj").await.unwrap();
        assert!(result.contains("Found 1 repository"));
        assert!(result.contains("/repo.git"));
    }

    #[tokio::test]
    async fn get_project_property_returns_formatted() {
        let (svc, repo) = test_service();
        repo.push_project_property(Ok("BAR".into()));

        let result = svc.get_project_property("proj", "FOO").await.unwrap();
        assert!(result.contains("FOO = BAR"));
    }

    // -- New endpoints: repositories -----------------------------------------

    #[tokio::test]
    async fn get_repo_property_returns_formatted() {
        let (svc, repo) = test_service();
        repo.push_repo_property(Ok("git".into()));

        let result = svc.get_repo_property("type", "myrepo").await.unwrap();
        assert!(result.contains("type = git"));
    }

    // -- New endpoints: system / suggest config ------------------------------

    #[tokio::test]
    async fn get_suggest_config_returns_formatted() {
        let (svc, repo) = test_service();
        repo.set_suggest_config(SuggestConfig {
            enabled: true,
            max_results: 10,
            min_chars: 0,
            allowed_projects: None,
            max_projects: 100,
            allowed_fields: vec!["full".into()],
            allow_complex_queries: true,
            allow_most_popular: true,
            show_scores: false,
            show_projects: true,
            show_time: false,
            rebuild_cron_config: "".into(),
            build_termination_time: 0,
            rebuild_thread_pool_size_in_ncpu_percent: 0,
            search_thread_pool_size_in_ncpu_percent: 0,
        });

        let result = svc.get_suggest_config().await.unwrap();
        assert!(result.contains("Suggester configuration"));
        assert!(result.contains("enabled: yes"));
    }

    #[tokio::test]
    async fn get_opengrok_version_returns_formatted() {
        let (svc, repo) = test_service();
        repo.set_version("1.14.11".into());

        let result = svc.get_opengrok_version().await.unwrap();
        assert!(result.contains("OpenGrok version: 1.14.11"));
    }

    #[tokio::test]
    async fn get_index_time_returns_formatted() {
        let (svc, repo) = test_service();
        repo.set_index_time("2026-07-25T02:16:48Z".into());

        let result = svc.get_index_time().await.unwrap();
        assert!(result.contains("Last index time: 2026-07-25T02:16:48Z"));
    }

    #[tokio::test]
    async fn health_check_alive() {
        let (svc, repo) = test_service();
        repo.set_ping_alive(true);

        let result = svc.health_check().await.unwrap();
        assert!(result.contains("alive"));
    }

    #[tokio::test]
    async fn health_check_unreachable() {
        let (svc, repo) = test_service();
        repo.set_ping_alive(false);

        let result = svc.health_check().await.unwrap();
        assert!(result.contains("unreachable"));
    }

    // -- Readiness ----------------------------------------------------------

    #[tokio::test]
    async fn readiness_returns_data_when_healthy() {
        let (svc, repo) = test_service();
        repo.set_ping_alive(true);
        repo.set_version("1.14.11".into());
        repo.set_index_time("2026-07-25T02:16:48+00:00".into());

        let readiness = svc.readiness(Duration::from_secs(2)).await;

        assert_eq!(
            readiness,
            Readiness {
                reachable: true,
                version: Some("1.14.11".into()),
                index_time: Some("2026-07-25T02:16:48+00:00".into()),
            }
        );
    }

    #[tokio::test]
    async fn readiness_unreachable_when_ping_fails() {
        let (svc, repo) = test_service();
        repo.set_ping_alive(false);
        repo.set_version("1.14.11".into());
        repo.set_index_time("2026-07-25T02:16:48+00:00".into());

        assert_eq!(
            svc.readiness(Duration::from_secs(2)).await,
            Readiness::unreachable()
        );
    }

    #[tokio::test]
    async fn readiness_tolerates_partial_metadata_failure() {
        let (svc, repo) = test_service();
        repo.set_ping_alive(true);
        repo.set_version("1.14.11".into());

        let readiness = svc.readiness(Duration::from_secs(2)).await;

        assert_eq!(
            readiness,
            Readiness {
                reachable: true,
                version: Some("1.14.11".into()),
                index_time: None,
            }
        );
    }

    #[tokio::test]
    async fn readiness_metadata_timeout_nulls_only_slow_field() {
        let (svc, repo) = test_service();
        repo.set_ping_alive(true);
        repo.set_version_delay(Duration::from_secs(5));
        repo.set_version("1.14.11".into());
        repo.set_index_time("2026-07-25T02:16:48+00:00".into());

        let readiness = svc.readiness(Duration::from_millis(200)).await;

        assert!(readiness.reachable);
        assert_eq!(readiness.version, None);
        assert_eq!(
            readiness.index_time.as_deref(),
            Some("2026-07-25T02:16:48+00:00")
        );
    }

    #[tokio::test]
    async fn readiness_ping_timeout_returns_unreachable() {
        let (svc, repo) = test_service();
        repo.set_ping_delay(Duration::from_secs(5));

        let readiness = svc.readiness(Duration::from_millis(20)).await;

        assert_eq!(readiness, Readiness::unreachable());
    }

    #[tokio::test]
    async fn readiness_ignores_rate_limit() {
        let (svc, repo) = test_service();
        let svc = svc.with_rate_limit(1, 1);
        repo.set_ping_alive(true);

        // Consume the only token in the bucket.
        svc.health_check().await.unwrap();

        let result = tokio::time::timeout(
            Duration::from_millis(200),
            svc.readiness(Duration::from_secs(1)),
        )
        .await;

        assert!(
            result.is_ok(),
            "readiness must not wait for a rate-limit token"
        );
        assert!(result.unwrap().reachable);
    }
}
