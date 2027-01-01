# Changelog

User-visible changes are recorded here. Versions follow the project policy in
[CONTRIBUTING.md](CONTRIBUTING.md).

## [Unreleased]

## [0.16.2] - 2027-01-01

### Fixed

- Preserve long connection strings in the macOS `security` store and when pasting at the hidden prompt. A trailing LF or CRLF no longer counts against the 64 KiB stdin limit. If an earlier login failed, run `auth login` again.

## [0.16.1] - 2026-12-22

### Fixed

- Count distinct values correctly when a dotted path crosses arrays of documents. Values repeated across array entries count once per parent document.

### Documentation

- Document `brew install cognelis/tools/mongodb-cli` in both the English and Simplified Chinese READMEs.

## [0.16.0] - 2026-12-22

### Added

- List field values with `documents distinct DATABASE COLLECTION FIELD`. Add `--counts` for document frequencies. Filtering, paging, offline plans and aggregation safeguards apply to both modes.

## [0.15.0] - 2026-12-22

### Added

- Run `skills status --check` in CI. It keeps the full report and exits 1 if any selected Skill is missing, different or unreadable. Plain `skills status` keeps its existing exit behavior.

### Fixed

- Reject status, preview and installation reports that would overwrite managed Skill files. The check runs before writing to any selected target.

## [0.14.1] - 2026-12-16

### Fixed

- Check export destinations before running commands. Reject directories, special files and paths that conflict with configuration, locks or managed credentials. For pipes, redirect standard output instead of passing a FIFO as an output file.

## [0.14.0] - 2026-12-15

### Fixed

- Reject exports to the active configuration file before executing the command.
- Reject zero as a document export limit. **Migration**: omit `--limit 0` to retain unlimited export or pass a positive limit to bound the export.

## [0.13.1] - 2026-12-11

### Changed

- License the original CLI, client library, plugins and main Skill under MIT. The eight adapted MongoDB skills retain Apache-2.0. Include the upstream notices in the npm package, native releases and Skill installations.

## [0.13.0] - 2026-12-11

### Added

- List local Skill roots with `skills targets`. Use `skills install` or `skills status` with `--target agents`, a named client, or `--dir ROOT`. Preview installation with `--dry-run`. Existing `codex`, `claude` and default two-destination calls remain supported. `all` and `both` select only those two destinations. The bundled Skill now records the CLI version in `metadata.cli-version`. Older top-level `version` fields remain readable.

## [0.12.0] - 2026-11-30

### Changed

- Check all selected Skill destinations for unreadable managed files before replacing local edits.
- Isolate custom configuration files by path for file, native keyring, and macOS security storage. The default configuration keeps its historical entries. Re-run `auth login` for old custom configurations (including `auth login --atlas` for Atlas). Ambiguous old entries remain untouched. File reads reject links and Unix files with non-private permissions.
- Preserve existing credential backends per account when changing the default. Migrations verify destination reads, restore overwritten destination entries on failure, and retry deferred source cleanup. Existing config files remain readable.
- Align bilingual zsh descriptions for configuration, authentication, profile management, and Skill commands, including their shared options and enum values.
- Save the verified profile before optional Skill installation. A separate Skill installation failure now returns the active profile and a targeted retry command.
- Inspect only regular managed Skill files and reject links or special files within the skill directory during installation or repair.

## [0.11.0] - 2026-11-30

### Changed

- Standardize script output, profile selection, timeout and version flags. Running without arguments prints help. Output files create missing parent directories.
- Add `--config-file PATH` for per-invocation settings and shell completion. Concurrent profile and credential changes in the same configuration directory are serialized.
- Migration: use `data.profiles[].name` for profile names and `data.current` for the selected profile in `profile list` and `config show`. Use `--version` directly for the bare version. Existing configuration files remain readable.

## [0.10.0] - 2026-11-30

### Added

- Choose English (default) or Chinese completion descriptions during `init`, or change them with `config set language en|zh`.

## [0.9.1] - 2026-11-30

### Fixed

- Show each zsh completion candidate on its own line, including enum values and saved profiles.

## [0.9.0] - 2026-11-30

### Added

- Atomically save ordinary command results or a full documents export with --out-file. Complete saved local profiles in zsh.

## [0.8.0] - 2026-11-30

### Added

- Print the main or a named bundled Skill as Markdown with skill show or skills show. Add auth status and config use.

## [0.7.2] - 2026-11-29

### Changed

- Keep empty projected documents visible in terminal results, including mixed result sets.
- Recognize Skill versions with inline YAML comments in local diagnostics and provide bilingual README guides.

## [0.7.1] - 2026-11-28

### Changed

- Published package and plugin metadata omit the maintainer email; development examples use portable paths. Native release builds remap local compiler paths.

## [0.7.0] - 2026-11-12

### Added

- `skills status [--target all|codex|claude]` inspects installed Skill files offline,
  reporting missing, changed and unreadable files, including same-version drift.
- `documents find|count|insert|update|delete|aggregate --dry-run` previews parsed
  requests without connecting. Plans preserve canonical EJSON types and sort order,
  show baseline write/confirmation requirements and JavaScript markers, and clearly
  distinguish requested paging from unchecked profile limits and authorization.
- Aggregation previews report `$out`/`$merge` destinations and unpaged write behavior.
  Even `--yes --dry-run` executes no database operation; count previews fetch no count.
- `documents update --update-file <path|->` reads a reviewed update document or
  pipeline from a file or stdin, mutually exclusive with inline `--update`.
- `--filter-file <path|->` works across documents find/count/export/update/delete and
  explain find/count, allowing one filter to be reused for inspection and execution.
  Conflicting sources, unreadable/invalid files and two update inputs using stdin
  are rejected without broadening scope.

### Fixed

- Index requirements recognize indexed OR, sort-merge and intersection plans with
  multiple branches, while still refusing collection scans, unknown or empty plans.
- Pagination no longer reports repeated or overflowed next offsets. Partial data and
  completeness warnings are retained.
- Update inputs are locally checked as documents or document pipelines before
  connection resolution, shared by preview and execution.

### Migration notes

- Existing CLI syntax remains supported. Rust callers constructing CLI arguments
  must accommodate `ReadFilterArgs`, `WriteFilterArgs` and the new file-input fields;
  `QueryArgs.filter` and count command filters now use `ReadFilterArgs`.
- Read filters remain optional; write filters remain explicit. Export cannot mix
  find-filter files and aggregation input. Invalid files never become an empty filter.
- Offline plans do not validate server operators, effective profile limits, matching
  counts, indexes or authorization. `$out`/`$merge` writes are not capped by automatic
  pagination. Skills describe exact-input reuse and preflight; JSON envelope versions
  remain unchanged.

## [0.5.0] - 2026-11-11

### Changed

- Record the maintainer as `dnvyrn` and document Codex/Claude
  collaboration. Future commits include meaningful rationale and validation,
  with AI co-author trailers only for actual participants; history is unchanged.

### Added

- Doctor now appends informational package-release and companion-Skill version
  checks, preserving connection health, exit codes, existing check order, and
  display layout. Release lookup is bounded to five seconds and can be skipped
  with `doctor --no-update-check`.
- Bundled Skills carry synchronized version metadata. Doctor distinguishes
  loaded and installed versions, detects stale or legacy unversioned copies,
  and suggests CLI upgrade, Skill refresh, and agent-context reload in order.
  Refresh legacy installations with `skills install` after upgrading.

## [0.4.4] - 2026-11-11

### Security

- File exports use exclusively created temporary files instead of predictable
  PID-based paths, preventing existing files or symlink targets from being
  overwritten during staging. Failed exports clean up only their own temporary
  file; successful exports remain atomic and use owner-only permissions on Unix.
  Workflows that intentionally share exported files must grant the required
  permissions explicitly after exporting.

## [0.4.3] - 2026-11-11

### Fixed

- Atlas token responses with an unrepresentable `expires_in` now fail with
  `incompatible_response` (exit 7), instead of panicking while caching the token.

## [0.4.2] - 2026-11-11

### Security

- Invalid connection strings now use a fixed validation message instead of
  forwarding driver parser diagnostics, which can echo decoded secret values.
  This covers environment connections and stdin login; exit codes are unchanged.

### Fixed

- Update the locked transitive `chacha20` dependency from the yanked 0.10.1 to
  0.10.2, which fixes SSE4.1 instructions being used by its SSE2 RNG backend.

## [0.4.1] - 2026-11-11

### Security

- Driver errors now remove secret-bearing URI query options as well as user
  information, including authentication mechanism properties and TLS passwords.
  Non-secret connection options and MongoDB error codes remain available.

## [0.4.0] - 2026-10-12

### Added

- `profile list` and `profile show` return `database`, the database a profile's
  connection string names.
- An unknown profile name fails with the configured profiles and their
  descriptions, so the next command can pick the right one.
- The top-level help ends with notes for coding agents: load the bundled skill,
  run `profile list` first, use production only when asked, and read stderr with
  `--raw`.

### Changed

- A `--limit` above the connection's `maxDocumentsPerQuery` exits 2 before
  connecting, instead of returning a page cut short at the cap that is easy to
  take for the whole result. Page with `--offset` or use `documents export`.
- Partial-result warnings suggest a larger `--limit` only when that would return
  more documents.
- The core skill asks agents to load it before the first mongodb-cli command,
  starts with a short checklist, and uses placeholder profile names in its
  examples.

## [0.3.1] - 2026-10-12

### Fixed

- `config set credential-store security --migrate` from the keychain reads each entry
  through `/usr/bin/security`, so every entry asks for approval once instead of once
  for this CLI build and again for `security`.

## [0.3.0] - 2026-10-12

### Added

- A choice of credential store: `config set credential-store keychain|security|file`,
  or `MONGODB_CLI_CREDENTIAL_STORE`. `security` uses macOS `/usr/bin/security`, so
  keychain approvals survive CLI upgrades. `file` keeps credentials in an owner-only
  file and needs confirmation in an interactive terminal. `--migrate` moves existing
  credentials to the new store.
- Connection strings without secrets, such as local servers and Atlas Local
  deployments, are kept in the config file and never touch a credential store.

### Changed

- A partial page adds a `meta.warnings` line with the next `--offset`, and `--raw`
  output writes warnings to stderr instead of dropping them.
- JSON usage errors carry clap's first line and tips instead of the whole usage
  text, and a positional argument that looks like JSON points to `--pipeline` or
  `--filter`.
- `doctor` reports where the connection string came from.
- The bundled skills trigger for MongoDB data questions unless the MongoDB MCP
  server is configured, with descriptions short enough for agents' skill lists.
  The core skill uses a production profile only when the request names production,
  answers questions about a whole environment from each of its profiles, never
  substitutes another environment's data for a refused command, runs `doctor` once
  per profile in a session, and adds a quick reference of common commands and their
  output shapes.

## [0.2.0] - 2026-10-12

### Added

- Profile descriptions: `profile add|update --description` records what an
  environment is for, and `profile list` and `profile show` return it. The bundled
  skills choose a profile by its name, description, and access, and ask the user
  when several profiles or none could match the request.

## [0.1.2] - 2026-10-12

### Changed

- Release binaries no longer include a symbol table, which makes them about a
  quarter smaller. Panic messages still name the source file and line; only
  `RUST_BACKTRACE` call stacks lose their function names.

### Fixed

- The npm installer no longer fails on slow connections. A binary download now
  fails only after 30 seconds without receiving data or 10 minutes in total,
  instead of having to finish within 30 seconds.

## [0.1.1] - 2026-10-12

### Changed

- npm releases are published from GitHub Actions through npm trusted publishing,
  so each version carries an npm provenance attestation.

## [0.1.0] - 2026-10-12

First release.

### Added

- Database commands covering the MongoDB MCP server 3.0.5 database tools:
  `databases list|stats|aggregate|drop`, `collections list|schema|stats|create|rename|drop`,
  `indexes list|create|drop` (classic, Atlas Search, and Vector Search),
  `documents find|count|export|aggregate|insert|update|delete`,
  `explain find|aggregate|count`, and `server info|logs`.
- `documents export`, which writes every matching document of a find or an
  aggregation as a relaxed or canonical Extended JSON array to stdout, or atomically
  to a file, without page or byte limits.
- Offset pagination with `meta.hasMore` and `meta.nextOffset`. Pages are capped at
  100 documents and 1 MiB by default (`--response-bytes-limit` and profile caps),
  and `meta.appliedLimits` names the cap that shortened a page. Finds and
  aggregations report a best-effort `meta.total`, and `$out`/`$merge` pipelines
  report `meta.writeTargets`.
- Named profiles whose connection strings are verified and stored in the
  operating-system keyring, and `MONGODB_URI` for CI. Profiles and environment
  connections are read-only by default, and single-host connection strings connect
  directly, as in mongosh.
- Profile safety settings: access mode, server-side JavaScript, index checks,
  document and byte caps, count time limits, and disabled and confirmation-required
  tools, with `MONGODB_CLI_*` equivalents for `MONGODB_URI` connections. Loosening a
  profile requires confirmation in an interactive terminal.
- Checks before any connection: read-only refusals, server-side JavaScript
  (`$where`, `$function`, `$accumulator`) refused by default, disabled and
  confirmation-required tools matched by MCP tool name, command, operation type,
  or category, and a required `--filter` for updates and deletes.
- A global `--yes` that confirms destructive or billable operations, and a global
  `--require-index` that refuses queries that would scan the whole collection.
- Guided `init`, ordered `doctor` diagnostics, `auth login|check|logout`, and a
  warning when a read-only connection's database user has write-capable roles.
- Atlas tools gating: the `atlas`, `local`, and `knowledge` groups and the `--atlas`
  flag of `auth login|logout` are disabled by default, hidden from help and
  completion, and enabled with `config set atlas-tools enabled` or
  `MONGODB_CLI_ATLAS_TOOLS`.
- `atlas` commands covering the MCP server's 22 Atlas tools: organizations,
  projects, clusters (including Performance Advisor and temporary-user `connect`),
  the IP access list, database users, alerts, regions, sample data, and Atlas Stream
  Processing. Every change requires read-write access and `--yes`.
- Atlas service-account credentials stored with `auth login --atlas` in the keyring,
  or read from `MONGODB_ATLAS_CLIENT_ID` and `MONGODB_ATLAS_CLIENT_SECRET`. Secrets
  are read only from stdin, files, or masked prompts and are never printed, and
  `doctor` checks Atlas credentials while Atlas tools are enabled.
- `local deployments list|create|delete|connect` for Atlas Local in Docker, using
  the MCP server's `atlas-local` library; `connect` saves the deployment as a
  profile without printing its connection string.
- `knowledge sources|search` for the MongoDB Assistant knowledge base.
- Nine Agent Skills, installed for Codex and Claude Code by `skills install` and
  `init`: the core `mongodb-cli` skill and eight topic skills adapted from MongoDB's
  agent-skills (Apache-2.0) to drive the CLI. Codex and Claude Code plugin manifests
  package the same skills.
- A stable JSON envelope with relaxed Extended JSON documents, human-readable
  tables, stable exit codes, shell completion, and npm and native release tooling.
