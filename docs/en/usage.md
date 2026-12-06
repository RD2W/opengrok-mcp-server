# Usage

Previous: [← Installation](./installation.md)
Next: [Architecture →](./architecture.md)

---

## Version

```bash
opengrok-mcp --version
```

Output includes version, author, commit hash, build date, and target platform.

> **Docker note:** When building the Docker image manually without `--build-arg GIT_HASH`,
> the commit hash will show as `unknown`. For correct metadata, pass the hash:
>
> ```bash
> docker build --build-arg GIT_HASH=$(git rev-parse HEAD) .
> ```

## Configuration reference

The configuration file is `config/config.toml`. See `config/config.example.toml` for
the annotated template. Environment variables override specific fields (listed below).

### `[opengrok]` — connection

| Field | Env var | Default | Description |
|---|---|---|---|---|
| `base_url` | `OPENGROK_URL` | `""` | **Required.** OpenGrok base URL (e.g. `https://opengrok.example.com`) |
| `timeout_secs` | `OPENGROK_TIMEOUT_SECS` | `30` | HTTP request timeout in seconds (max response body: 50 MB) |
| `ca_cert` | `OPENGROK_CA_CERT`, `SSL_CERT_FILE` | — | Custom CA certificate PEM file path (loaded in addition to system trust store; `OPENGROK_CA_CERT` takes priority) |
| `ca_cert_dir` | `OPENGROK_CA_CERT_DIR`, `SSL_CERT_DIR` | — | Directory of CA certificate files (.crt, .pem); `OPENGROK_CA_CERT_DIR` takes priority |
| `verify_ssl` | `OPENGROK_VERIFY_SSL` | `true` | Enable/disable TLS certificate verification (use `false`/`0`/`no` to disable) |

### `[opengrok.auth]` — authentication

| Field          | Default            | Description                                                                        |
|----------------|--------------------|------------------------------------------------------------------------------------|
| `mode`         | `"none"`           | `"token"`, `"basic"`, or `"none"`                                                  |
| `token_env`    | `"OPENGROK_TOKEN"` | Env var name for the Bearer token (only for `mode = "token"`)                      |
| `username_env` | —                  | Env var name for Basic auth username (only for `mode = "basic"`; **must be set**)  |
| `password_env` | —                  | Env var name for Basic auth password (only for `mode = "basic"`; empty if not set) |

Credentials are never stored in the config file — only the env var names.

### `[service]` — behaviour

| Field                 | Env var                   | Default | Description                                                                 |
|-----------------------|---------------------------|---------|-----------------------------------------------------------------------------|
| `strip_html`          | `MCP_STRIP_HTML`          | `true`  | Strip `<b>` HTML tags from search lines (`true`/`false`/`1`/`0`/`yes`/`no`) |
| `max_hits_per_file`   | `MCP_MAX_HITS_PER_FILE`   | `10`    | Max matching lines per file in results                                      |
| `default_max_results` | `MCP_DEFAULT_MAX_RESULTS` | `25`    | Default result limit when client doesn't specify                            |

### `[cache]` — in-memory cache (search results only)

| Field         | Env var                 | Default | Description                                                |
|---------------|-------------------------|---------|------------------------------------------------------------|
| `enabled`     | `MCP_CACHE_ENABLED`     | `false` | Enable/disable cache (`Mutex<LruCache>` with LRU eviction) |
| `ttl_secs`    | `MCP_CACHE_TTL_SECS`    | `300`   | Entry lifetime in seconds (lazy eviction on access)        |
| `max_entries` | `MCP_CACHE_MAX_ENTRIES` | `1000`  | Max cached responses (LRU eviction on overflow)            |

### `[rate_limit]` — token bucket (GCRA via governor)

| Field                 | Env var                  | Default | Description                  |
|-----------------------|--------------------------|---------|------------------------------|
| `enabled`             | `MCP_RATE_LIMIT_ENABLED` | `false` | Enable/disable rate limiting |
| `requests_per_second` | `MCP_RATE_LIMIT_RPS`     | `5`     | Sustained request rate       |
| `burst`               | `MCP_RATE_LIMIT_BURST`   | `10`    | Burst capacity               |

### `[transport]` — server mode

| Field            | Env var             | Default            | Description                                                                           |
|------------------|---------------------|--------------------|---------------------------------------------------------------------------------------|
| `mode`           | `MCP_TRANSPORT`     | `"both"`           | `"stdio"`, `"http"`, or `"both"`                                                      |
| `bind_addr`      | `MCP_BIND_ADDR`     | `"127.0.0.1:8080"` | HTTP bind address                                                                     |
| `http_path`      | `MCP_HTTP_PATH`     | `"/mcp"`           | MCP endpoint path                                                                     |
| `health_path`    | `MCP_HEALTH_PATH`   | `"/healthz"`       | Liveness endpoint                                                                     |
| `ready_path`     | `MCP_READY_PATH`    | `"/readyz"`        | Readiness endpoint                                                                    |
| `ready_timeout_secs` | `MCP_READY_TIMEOUT_SECS` | `2`        | Readiness probe budget in seconds (applies only to `/readyz`)                         |
| `metrics_path`   | `MCP_METRICS_PATH`  | `"/metrics"`       | Prometheus metrics endpoint                                                           |
| `allowed_hosts`  | `MCP_ALLOWED_HOSTS` | `[]`               | Allowed Host header values (comma-separated in env; DNS rebinding protection)         |
| `mcp_auth_token` | `MCP_AUTH_TOKEN`    | `""`               | Bearer token for MCP endpoint auth (empty = disabled). Can be set in TOML or via env. |

#### MCP server-side token auth

Set `mcp_auth_token` in `config.toml` or the `MCP_AUTH_TOKEN` environment variable.
When non-empty, every incoming request to the MCP endpoint must include:

```
Authorization: Bearer <token>
```

Requests without a matching token receive **HTTP 401 Unauthorized**. Token
comparison uses `subtle::ConstantTimeEq` (timing-safe). This only affects
HTTP transport — stdio transport is unaffected. Empty token disables auth.

```toml
[transport]
mcp_auth_token = "shared-secret-12345"
```

Or via env: `export MCP_AUTH_TOKEN=shared-secret-12345`

> This is **inbound** auth for the MCP server itself — separate from the
> `[opengrok.auth]` section which configures **outbound** auth to OpenGrok.

### `[log]`

| Field   | Env var                     | Default  | Description                                                         |
|---------|-----------------------------|----------|---------------------------------------------------------------------|
| `level` | `MCP_LOG_LEVEL`, `RUST_LOG` | `"info"` | `trace`, `debug`, `info`, `warn`, `error` (`RUST_LOG` applied last) |

---

## Transport modes

### stdio mode

```toml
[transport]
mode = "stdio"
```

The server reads MCP messages from stdin and writes to stdout. Use this:

- With `docker exec` for containerised OpenGrok sidecars
- With Claude Desktop or other local MCP clients
- For debugging — easy to pipe test JSON messages

### HTTP mode (Streamable HTTP)

```toml
[transport]
mode = "http"
bind_addr = "0.0.0.0:8080"
```

The server starts an HTTP server with:

- MCP endpoint at the configured `http_path` (`/mcp`)
- Health check at `/healthz`
- Readiness check at `/readyz`
- Prometheus metrics at `/metrics`

Use this for multi-client deployments, remote access, or when the MCP client
doesn't support process spawning.

### both mode

```toml
[transport]
mode = "both"
```

Runs stdio and HTTP simultaneously. Useful for debugging HTTP deployments:
the stdio channel lets you inspect traffic while the HTTP server handles
production load.

---

## DNS rebinding protection

In HTTP mode, rmcp validates the `Host` header against `allowed_hosts`. Configure
it for your deployment:

```toml
# Docker — clients connect via container name
allowed_hosts = ["localhost", "127.0.0.1", "opengrok-mcp", "opengrok-mcp:8004"]

# Public deployment behind a reverse proxy
allowed_hosts = ["localhost", "mcp.example.com"]
```

Empty `allowed_hosts` accepts requests from any host.

---

## Health endpoints

| Endpoint       | Behaviour                                                                        |
|----------------|----------------------------------------------------------------------------------|
| `GET /healthz` | Always `200 OK` if the process is alive                                          |
| `GET /readyz`  | `200` when the OpenGrok ping succeeds; `503` when it fails or times out          |
| `GET /metrics` | Prometheus text format — request counters, latencies, cache hits/misses          |

`/readyz` returns real OpenGrok data:

```json
{
  "status": "ready",
  "opengrok": {
    "reachable": true,
    "version": "1.14.11",
    "index_time": "2026-07-25T02:16:48+00:00"
  }
}
```

When OpenGrok is unreachable or the ping exceeds the probe budget, the response
is `503` with `"status": "not_ready"` and `"reachable": false`. Version and
index-time are informational: if either call fails or times out, that field is
`null`, the other fields are still returned, and the status stays `200` because
the ping already proved reachability. The probe is bounded by
`transport.ready_timeout_secs` (environment `MCP_READY_TIMEOUT_SECS`, default
`2` seconds). It bypasses the result cache and the outbound rate limiter.

### Docker health check

```yaml
healthcheck:
  test: ["CMD", "wget", "-qO-", "http://localhost:8080/healthz"]
  interval: 30s
  retries: 3
```

---

## MCP tools reference

The server exposes **25 tools** covering the full OpenGrok REST API.

### Search tools

| Tool                | Description                                       | Key parameters                                                                                                                  |
|---------------------|---------------------------------------------------|---------------------------------------------------------------------------------------------------------------------------------|
| `search_code`       | Full-text search (Lucene syntax)                  | `query`, `project?`, `max_results`                                                                                              |
| `search_definition` | Find symbol definitions                           | `symbol`, `project?`, `max_results`                                                                                             |
| `search_references` | Find all references to a symbol                   | `symbol`, `project?`, `max_results`                                                                                             |
| `search_file_path`  | Search for files by path glob                     | `path`, `project?`, `max_results`                                                                                               |
| `search_history`    | Search file history/changelog                     | `hist`, `project?`, `max_results`                                                                                               |
| `advanced_search`   | Advanced search (all fields, pagination, sorting) | `full?`, `def?`, `symbol?`, `path?`, `hist?`, `file_type?`, `project?`, `max_results?`, `start?`, `max_hits_per_file?`, `sort?` |
| `suggest`           | Query autocomplete suggestions                    | `project`, `field`, `caret`, `full?`, `defs?`, `refs?`, `path?`, `file_type?`                                                   |

### File tools

| Tool                   | Description                                     | Key parameters                          |
|------------------------|-------------------------------------------------|-----------------------------------------|
| `get_file_content`     | Retrieve raw file content                       | `project`, `path`                       |
| `get_file_definitions` | List definitions (functions, classes) in a file | `path`                                  |
| `get_file_genre`       | File type (PLAIN, XREFABLE, IMAGE, DATA, HTML)  | `path`                                  |
| `get_history`          | File revision history                           | `path`, `start?`, `max?`, `with_files?` |
| `get_annotation`       | Annotation (blame) for a file                   | `path`                                  |

### Directory & project tools

| Tool                    | Description                                     | Key parameters                      |
|-------------------------|-------------------------------------------------|-------------------------------------|
| `list_directory`        | List directory contents                         | `path`                              |
| `list_indexed_projects` | List indexed projects                           | —                                   |
| `list_all_projects`     | List all projects (including non-indexed)       | —                                   |
| `list_groups`           | List project groups                             | —                                   |
| `get_group_projects`    | Projects within a group (including subgroups)   | `group`                             |
| `list_project_files`    | List files in a project from index              | `project`, `path?` (default: `"/"`) |
| `list_project_repos`    | Repository paths for a project                  | `project`                           |
| `get_project_property`  | Per-project property value                      | `project`, `name`                   |
| `get_repo_property`     | Repository property (type, branch, remote, ...) | `field`, `repository`               |

### System tools

| Tool                   | Description                | Key parameters |
|------------------------|----------------------------|----------------|
| `get_suggest_config`   | Suggester configuration    | —              |
| `get_index_time`       | Last index time (ISO 8601) | —              |
| `get_opengrok_version` | OpenGrok version string    | —              |
| `health_check`         | Check OpenGrok liveness    | —              |

### Path convention and argument validation

Paths in the source tree are absolute and start with an indexed project:
`/PROJECT/path/to/file`. For example:

```
Tool: list_directory
path: "/sample-project/src"
```

`get_file_content` and `list_project_files` take the project separately and
expect a path relative to that project root:

```
Tool: get_file_content
project: "sample-project"
path: "src/main.c"
```

Arguments are validated before any request reaches OpenGrok:

- Unknown argument fields are rejected: schemas declare
  `additionalProperties: false` and deserialization refuses extra keys.
- `max_results` must be within `1..=1000`.
- `max_hits_per_file` must be within `0..=1000` (`0` means unlimited).
- `start` must be within `0..=4294967295`.
- An invalid value returns a short `invalid argument '<field>': ...` message
  and the tool call fails without contacting OpenGrok.

For the search tools, `project` is optional: an empty or whitespace-only value
means "all projects".

When OpenGrok answers `404` because a path does not start with a project, the
error lists up to 10 available project prefixes (for example,
`path must start with an indexed project: /sample-project, ...`) instead of
returning an HTML page.

### Result format

All search results are returned as formatted text with:
- Total hit count and per-file results
- Line numbers and matching line content
- Search duration in milliseconds
- Pagination hints when `has_more` is indicated by the API

HTML tags are stripped from result lines when `strip_html = true`.

### Pagination

Use the `start` parameter in `advanced_search` for offset-based pagination:

```
Tool: advanced_search
full: "sample_symbol"
project: "sample-project"
start: 25
```

The server transparently handles OpenGrok's pagination mechanics.
