# mongodb-cli

[English](README.md) · **简体中文**

在终端查询 MongoDB 文档、运行聚合、导出数据、检查索引与执行计划。每个连接 profile 有独立的凭据、访问模式和查询限制，可以让生产环境保持只读，同时允许测试环境写入。新 profile 默认只读。

[安装](#安装) · [认证与多环境](#认证与多环境) · [分页与完整导出](#分页与完整导出) · [写入保护](#写入保护) · [Atlas 工具](#atlas-工具) · [Agent Skills 和插件](#agent-skills-和插件)

## 快速开始

在 macOS 或 Linux 上可通过 [Homebrew](https://github.com/cognelis/homebrew-tools) 安装，包含 Bash、Zsh 和 Fish 补全。

```sh
brew install cognelis/tools/mongodb-cli
mongodb-cli --version
```

也可以通过 npm 安装，需要 Node.js 18 或更高版本。

```sh
npm install -g @cognelis/mongodb-cli
mongodb-cli --version
```

连接前可以先[生成离线请求计划](#离线预览与文件导出)，无需配置 profile 或凭据。

在隐藏输入的提示中填写连接串，保留默认的只读模式。诊断通过后可列出当前账号有权查看的数据库。

```sh
mongodb-cli init
mongodb-cli doctor --output json
mongodb-cli databases list
```

## 日常管理命令

| 用途 | 命令 |
|---|---|
| 查看帮助或版本 | `help`、`help profile`、`version`、`--version` |
| 初次配置和诊断 | `init`、`doctor` |
| 管理连接配置 | `profile add/update/list/show/use/remove` |
| 管理认证 | `auth status` 查看本地凭据来源，`auth check` 向服务验证身份。用 `auth login/logout` 保存或移除登录。 |
| 管理配置文件 | `config path`、`config show`、`config use NAME`、`config set`（可设置的项目因 CLI 而异） |
| 阅读或维护 Agent Skill | `skill show` 输出内置 Markdown；`skill status/install --target NAME` 检查或更新已安装的副本。也可以用复数 `skills`。 |

命令前加 `mongodb-cli`。例如，首次登录前就能运行 `mongodb-cli skill show`。脚本可用 `mongodb-cli profile list --output json`，生成补全脚本可用 `mongodb-cli completion zsh`。

`--config-file PATH` 为本次调用指定配置文件，优先于 `MONGODB_CLI_CONFIG`。脚本可从 `profile list` 和 `config show` 的 `data.current` 读取当前 profile，从 `data.profiles[]` 逐项读取 `name`。使用 `config set default-profile NAME` 选择默认 profile。新名称以 ASCII 字母或数字开头，可含字母、数字、点、下划线和连字符，长度最多 64 个字符。

验证通过后，`init` 会先保存并启用 profile；若可选的 Skill 安装失败，回执会给出对应目标的重试命令。

`documents export --out-file PATH` 将全部匹配的文档以 Extended JSON 数组写入文件，stdout 为空；使用 `--out PATH` 可另获导出数量等信息。

使用 `--json` 输出 JSON 信封，`--output text` 输出终端视图，`--raw` 或 `--output raw` 输出数据本身，`--timeout-seconds N` 按秒指定超时。`--out-file PATH` 会创建父目录并原子替换目标。补全脚本和 Skill Markdown 始终写作纯文本。

阅读专用 Skill 可用 `mongodb-cli skill show mongodb-cli-query-optimizer`。

### 脚本速查

| 命令 | 脚本读取的结果 |
| --- | --- |
| `mongodb-cli --version` | 仅包版本号。 |
| `mongodb-cli version --json` | 包版本号在 `.data.version`。 |
| `mongodb-cli profile list --json`、`mongodb-cli config show --json` | 空配置的 `.data.current` 为 `null`，`.data.profiles` 为 `[]`。 |
| `mongodb-cli skills status --json` | 逐项读取 `.data[].status`。检查成功返回 0，其中仍可有 `missing` 项。 |

## 安装

npm 启动器需要 Node.js 18 或更高版本。它下载对应平台的原生程序并校验 SHA-256，无需安装 Rust。支持 macOS 12+、使用 glibc 2.35+ 和 `libdbus-1` 的 Linux，以及 Windows，架构均为 x64 或 ARM64。Alpine/musl 需要从源码构建。[npm 安装要求](build/npm/README.md) · [独立程序下载](https://github.com/cognelis/mongodb-cli/releases)

从源码安装需使用稳定版 Rust：

```sh
cargo build --release
cargo install --path crates/mongodb-cli --locked
mongodb-cli version --output json
```

## 认证与多环境

交互运行 `mongodb-cli init`。它会隐藏输入的连接串，验证连接，询问访问模式，再保存并激活 profile，默认安装 Codex 和 Claude Code 的 Skill。重定向输入或输出时会显示等效的非交互命令。

CI 中通过密钥管理注入 `MONGODB_URI`，并关闭 shell 跟踪。环境连接默认只读。脚本需要持久化多个连接时，可通过掩码提示或标准输入登录：

```sh
mongodb-cli profile add test --access read-write --description "Shared test cluster"
printf '%s\n' "$TEST_MONGODB_URI" | mongodb-cli --profile test auth login --uri-stdin
mongodb-cli profile add prod --description "Production orders cluster, reporting only"
mongodb-cli --profile prod auth login
mongodb-cli profile use test
mongodb-cli --profile prod doctor --output json
```

连接选择顺序为显式 `--profile`、`MONGODB_URI`、默认 profile。显式指定 profile 会忽略环境连接串，并在 `meta.warnings` 中提示。`profile use` 修改默认 profile。`--no-verify` 仅适用于有意进行的离线配置。错误提示和 `config show` 均隐藏连接串中的敏感内容。

### 凭据存储

| 存储选项 | 连接串或 Atlas 凭据的位置 |
|---|---|
| `keychain`（默认） | 系统凭据库。macOS 升级二进制后可能再次要求批准。 |
| `security`（macOS） | 系统 `/usr/bin/security` 访问同一登录钥匙串，可按条目选择“始终允许”。 |
| `file` | 配置文件旁的 `credentials.toml`，明文且仅当前用户可读，交互切换时需要确认。 |

可通过 `auth login --uri-stdin` 传入单行长凭据。64 KiB 上限不计末尾的 LF 或 CRLF。如果超过 macOS `security` 命令的缓冲区，CLI 会通过原生接口写入同一个钥匙串条目，系统可能再次请求授权。

更改 `credential-store` 会为新 profile 设置默认后端。已有账号保留原存储引用，可加 `--migrate` 迁移。迁移会逐项读回新凭据，统一保存引用后才清理源端；若出现待清理提示，重新执行同一条带 `--migrate` 的命令。回执包含 `data.credentialStore` 和 `data.migrated`。尚无已保存来源的账号可使用环境变量指定存储后端。 MongoDB 分别处理数据库连接串和 Atlas 服务账号，无敏感信息的连接串可保存在配置文件中。

系统默认配置沿用既有的钥匙串服务和 `credentials.toml`。通过 `--config-file` 或 `MONGODB_CLI_CONFIG` 选择的自定义配置按完整路径隔离钥匙串和本地凭据文件，即使两个配置位于同目录且 profile 同名，也可分别登录和退出。复制、移动或重命名配置后会使用独立存储。升级前使用共享存储的自定义配置，需要逐个执行 `mongodb-cli --config-file PATH --profile NAME auth login` 重新保存含密钥的账号。Atlas 服务账号还需执行 `auth login --atlas`。旧共享凭据保留原样。Unix 下仅读取当前用户拥有、组和其他用户均无权限的普通文件。符号链接会被拒绝。

## 连接诊断

```sh
mongodb-cli doctor --output json
```

`doctor` 依次检查版本、连接配置、凭据、服务器连通性、拓扑和认证。启用 Atlas 工具后还会检查 Atlas 凭据、令牌和 API。诊断失败时报告仍在 stdout；脚本需检查退出码，并查看哪些检查是 `fail` 或 `skipped`。

检查失败时，`doctor --no-update-check --json --out-file report.json` 会保留原文件，诊断报告仍输出到 stdout。脚本应检查退出码，并读取 `.data` 中按顺序排列的检查项。

## 查询、导出与索引

将示例中的 `shop` 和 `orders` 换成自己的数据库和集合。最后的更新文档和创建索引示例需要可写的测试 profile。

```sh
# 查看数据库、集合和字段
mongodb-cli --output json databases list
mongodb-cli --output json collections list shop
mongodb-cli --output json collections schema shop orders --sample-size 200

# 查询文档
mongodb-cli --output json documents find shop orders \
  --filter '{"status": "failed", "createdAt": {"$gte": {"$date": "2026-10-01T00:00:00Z"}}}' \
  --sort '{"createdAt": -1}' --projection '{"items": 0}' --limit 20
mongodb-cli --output json documents count shop orders --filter '{"status": "failed"}'
mongodb-cli --output json documents distinct shop orders status --counts --limit 10
mongodb-cli --output json documents aggregate shop orders \
  --pipeline '[{"$group": {"_id": "$status", "n": {"$sum": 1}}}]'
printf '%s' "$PIPELINE_JSON" | mongodb-cli --output json documents aggregate shop orders --file -

# 导出所有匹配文档
mongodb-cli documents export shop orders --filter '{"status": "failed"}' > failed-orders.json
mongodb-cli --output json documents export shop orders --pipeline '[{"$match": {"total": {"$gt": 100}}}]' \
  --format canonical --out big-orders.json

# 查看执行计划、索引和存储信息
mongodb-cli --output json explain find shop orders --filter '{"status": "failed"}' --verbosity execution-stats
mongodb-cli --output json indexes list shop orders --type all
mongodb-cli --output json collections stats shop orders
mongodb-cli --output json server logs --type global --limit 100

# 以下命令通过可写 profile 修改数据或索引
mongodb-cli --profile test --output json documents update shop orders \
  --filter '{"status": "stuck"}' --update '{"$set": {"status": "failed"}}'
mongodb-cli --profile test --output json indexes create shop orders \
  --keys '{"status": 1, "createdAt": -1}' --options '{"name": "status_recent"}'
mongodb-cli --profile test --output json documents delete shop orders --filter '{"status": "test"}' --yes
```

过滤、投影、排序、索引键、更新和管道均使用 Extended JSON，例如 `{"$oid":"…"}`、`{"$date":"…"}`。复合排序和复合索引键保留字段顺序。更新接受更新文档或更新管道。可以用 `collections schema` 采样字段，用 `explain find|aggregate|count` 检查执行计划，用 `indexes list --type all` 同时查看普通和 Search 索引。`server logs` 返回最近的日志。

### 分页与完整导出

`documents distinct` 按字段值升序返回去重结果，支持 `address.city` 等聚合字段路径。加 `--counts` 后按文档数降序、取值升序排列。跳过缺失字段和空数组，保留显式 null。同一文档的数组里出现多次的值只计一次。该只读查询沿用 `documents aggregate` 的权限和限制，可用 `--dry-run` 查看管道。分页仅限制返回量，分组仍需处理全部匹配文档，大集合请先用 `--filter` 或 `--filter-file` 缩小范围。

`documents find`、`documents distinct`、`documents aggregate`、`databases aggregate` 默认取 10 条。用 `--limit` 控制单页条数，`--offset` 跳过已读文档。读取 JSON 中的 `meta.hasMore`，为真时把 `meta.nextOffset` 用于下一次调用。不要仅根据条数判断是否读完。

- profile 默认每页最多 100 条。显式请求超出 `max_documents_per_query` 会以 2 退出。每页还受字节数限制，`meta.appliedLimits` 和 `meta.warnings` 解释截断原因。
- 第一条文档就超过字节上限时，返回 `response_too_large`（退出码 7）；可减少投影字段或调整允许的字节上限。`meta.total` 是尽力而为的计数，超时可能只有警告。
- `documents export` 可导出全部匹配文档，支持 relaxed 或 canonical Extended JSON。默认向 stdout 输出 JSON 数组；`--out PATH` 成功后才原子替换目标文件。导出是读操作，拒绝含 `$out` 或 `$merge` 的管道。

### 终端与脚本输出

空投影文档显示为 `(empty object)`，仍算一条已返回的记录。脚本请读取 JSON 数组与分页元数据。

```json
{
  "schemaVersion": "1",
  "command": "documents.find",
  "data": [{"_id": {"$oid": "65f1a2b3c4d5e6f708192a3b"}, "status": "failed"}],
  "meta": {
    "profile": "prod",
    "access": "read-only",
    "elapsedMs": 42,
    "limit": 10,
    "offset": 0,
    "total": 1,
    "hasMore": false
  }
}
```

终端默认显示表格，管道或 `--output json` 返回带版本的 JSON。`data` 是结果，`meta` 包含 profile、访问模式、分页和警告。`--raw` 只输出数据，分页警告写到 stderr。终端长值可能以省略号结尾，JSON 保留完整数据。常规错误在 stderr，JSON 错误含 `code`、`message`，有时也含 `hint`、`serverCode` 和 `codeName`。

## 写入保护

### 访问模式与确认

生产 profile 建议使用仅有数据库读取权限的账号。只读连接会拒绝插入、更新、删除、DDL 和带 `$out` 或 `$merge` 的聚合。更新和删除必须显式提供 `--filter` 或 `--filter-file`；空对象 `{}` 将选中全部文档。

删除文档、删除集合或索引、删除数据库、覆盖目标集合的重命名、写入型聚合等还需要 `--yes`。Atlas 的变更或计费操作同样需要可写访问和 `--yes`。`--yes` 无法绕过 profile 的只读限制。客户端超时时，已发出的写入可能部分完成，请先核对结果再重试。

### 服务端 JavaScript、索引与禁用工具

默认拒绝在过滤器、投影、管道或更新中使用 `$where`、`$function` 和 `$accumulator`。生产查询可用 `--require-index` 或 profile 的 `--index-check on` 预检执行计划。确认存在全表扫描时拒绝执行；无法检查计划时会带警告继续。向量检索检查具名 Search 索引是否存在。

`disabled_tools` 拒绝匹配命令，`confirmation_required_tools` 追加需要 `--yes` 的命令。条目可匹配 MCP 工具名、点分命令名、操作类型或 `mongodb`、`atlas` 分类。这两组规则不适用于不选择 profile 的 `local` 和 `knowledge` 命令。

## Profile 设置与环境变量

`profile add NAME` 和 `profile update NAME` 接受以下参数，保存在配置文件的 `[profiles.NAME]` 下：

| 参数 | TOML 键 | 默认值 | 作用 |
| --- | --- | --- | --- |
| `--description TEXT` | `description` | 无 | 环境用途，显示在 `profile list` 和 `profile show` 中 |
| `--access read-only\|read-write` | `access` | `read-only` | 是否允许写入 |
| `--server-side-js allow\|deny` | `server_side_js` | `deny` | 是否允许服务端执行 `$where`、`$function`、`$accumulator` |
| `--index-check on\|off` | `index_check` | 关闭 | 拒绝全表扫描 |
| `--max-documents-per-query N` | `max_documents_per_query` | 100 | 每页文档上限，0 表示无限制 |
| `--max-bytes-per-query N` | `max_bytes_per_query` | 16777216 | 每页字节上限，0 表示无限制 |
| `--query-count-max-time-ms N` | `query_count_max_time_ms` | 10000 | find 计数的超时（毫秒） |
| `--aggregation-count-max-time-ms N` | `aggregation_count_max_time_ms` | 60000 | 聚合计数的超时（毫秒） |
| `--disabled-tools a,b` | `disabled_tools` | 无 | 禁用的工具、命令、类型或分类 |
| `--confirmation-required-tools a,b` | `confirmation_required_tools` | 无 | 额外要求 `--yes` 的命令 |

列表参数会替换整份列表，空字符串可清除列表或说明。说明须为一行，最多 200 个字符。将现有 profile 改为可写、允许服务端 JavaScript，或从禁用/确认列表中移除条目，需由用户在交互终端确认。Skill 根据名称、说明和访问模式选择 profile，有歧义时询问用户。

| 变量 | 用途 |
| --- | --- |
| `MONGODB_URI` | 自动化连接串，显式指定 profile 时忽略 |
| `MONGODB_CLI_ACCESS` | 环境连接或 Atlas 环境凭据的访问模式，默认 `read-only` |
| `MONGODB_CLI_ALLOW_SERVER_SIDE_JS` | 允许或禁用服务端 JavaScript（`true`/`1` 或 `false`/`0`） |
| `MONGODB_CLI_INDEX_CHECK` | 开启或关闭索引检查（`true`/`1` 或 `false`/`0`） |
| `MONGODB_CLI_MAX_DOCUMENTS_PER_QUERY`, `MONGODB_CLI_MAX_BYTES_PER_QUERY` | 文档数和字节数上限 |
| `MONGODB_CLI_QUERY_COUNT_MAX_TIME_MS`, `MONGODB_CLI_AGGREGATION_COUNT_MAX_TIME_MS` | 查询与聚合计数的超时 |
| `MONGODB_CLI_DISABLED_TOOLS`, `MONGODB_CLI_CONFIRMATION_REQUIRED_TOOLS` | 逗号分隔的禁用或需确认工具 |
| `MONGODB_ATLAS_CLIENT_ID`, `MONGODB_ATLAS_CLIENT_SECRET` | Atlas 服务账号 ID 和 secret，必须成对配置 |
| `MONGODB_CLI_ATLAS_BASE_URL` | Atlas 地址，默认 `https://cloud.mongodb.com/` |
| `MONGODB_CLI_ATLAS_TOOLS` | 覆盖 `atlas_tools`，值为 `enabled` 或 `disabled` |
| `MONGODB_CLI_CREDENTIAL_STORE` | 覆盖 `credential_store`，可选 `keychain`、`security`、`file` |
| `MONGODB_CLI_KNOWLEDGE_BASE_URL` | 知识库 API 根地址，末尾须为 `/` |
| `MONGODB_CLI_VOYAGE_API_KEY` | 新 Atlas Local 部署用于自动嵌入的 Voyage AI Key |
| `DOCKER_HOST` | Docker 端点，默认 `unix:///var/run/docker.sock` |
| `HTTPS_PROXY`, `HTTP_PROXY`, `NO_PROXY` | Atlas 和知识库请求的代理设置 |
| `MONGODB_CLI_CONFIG` | 另选配置文件路径 |
| `CLAUDE_CONFIG_DIR` | 安装 Skill 时使用的 Claude Code 配置目录 |

环境连接的访问和查询限制只用于 `MONGODB_URI`；已选择的 profile 使用自己的设置。

## 离线审阅读写操作

```sh
mongodb-cli documents update app orders --filter '{"status":"failed"}' --update '{"$set":{"reviewed":true}}' --dry-run --output json
mongodb-cli documents delete app orders --filter '{"expired":true}' --dry-run --output json
mongodb-cli documents insert app orders --documents '{"name":"draft"}' --dry-run --output json
```

`documents find|count|distinct|insert|update|delete|aggregate` 支持 `--dry-run`。结果为 `documents.plan`，包含 `executed: false`、规范化 EJSON、请求范围和所需访问权限。不会读取凭据、连接服务器或写入。`local_shape_only` 仅表示输入结构通过本地检查，实际匹配数量、权限、索引和服务器兼容性仍需核对。

### 复用更新文件和过滤文件

```sh
mongodb-cli documents update app orders --filter '{"status":"failed"}' --update-file update.json --dry-run --output json
cat update.json | mongodb-cli documents update app orders --filter '{"status":"failed"}' --update-file - --dry-run --output json
```

更新只能选 `--update` 或 `--update-file` 中的一种；文件可以是更新文档或管道数组。`-` 表示读标准输入。

```sh
mongodb-cli documents update app orders --filter-file filter.json --update-file update.json --dry-run --output json
mongodb-cli documents delete app orders --filter-file filter.json --dry-run --output json
```

过滤文件必须包含一个 Extended JSON 对象。空文件或读取失败会报错，不会被解释为 `{}`。一次命令仅能有一个来源占用 stdin。

### 审阅聚合与读操作

```sh
mongodb-cli documents aggregate app orders --file pipeline.json --dry-run --output json
```

检查 `request.pipeline`、`writeTargets`、`requiresWriteAccess`、`requiresYesByDefault` 和服务端 JavaScript 标志。即使带 `--yes`，预览仍只生成计划。确认目标 profile 并通过诊断后，再复用审阅过的文件执行。

```sh
mongodb-cli documents count app orders --filter-file filter.json --output json
mongodb-cli documents find app orders --filter-file filter.json --limit 10 --output json
mongodb-cli explain find app orders --filter-file filter.json --output json
mongodb-cli documents export app orders --filter-file filter.json --out matched.json
```

```sh
mongodb-cli documents find app orders --filter '{"status":"failed"}' --projection '{"_id":0,"status":1}' --sort '{"createdAt":-1,"_id":1}' --limit 10 --dry-run --output json
mongodb-cli documents count app orders --filter-file filter.json --dry-run --output json
```

find 的计划只记录请求的分页参数，实际页大小还取决于 profile。count 不分页。计划会包含输入值，保存和分享前应检查内容。

## Atlas 工具

这三组工具默认关闭，并从帮助和补全中隐藏。按需启用：

```sh
mongodb-cli config set atlas-tools enabled   # 也可用 disabled 关闭
```

`MONGODB_CLI_ATLAS_TOOLS=enabled` 或 `disabled` 可临时覆盖设置。

### 管理 MongoDB Atlas

Atlas 使用服务账号和 OAuth 客户端凭据，命令结束后撤销令牌。交互登录会隐藏凭据；CI 也可同时注入 `MONGODB_ATLAS_CLIENT_ID` 和 `MONGODB_ATLAS_CLIENT_SECRET`。

```sh
# 通过隐藏输入的提示，为指定 profile 保存凭据。
mongodb-cli config set atlas-tools enabled
mongodb-cli profile add atlas-admin --access read-write
mongodb-cli --profile atlas-admin auth login --atlas
mongodb-cli --profile atlas-admin doctor --output json
mongodb-cli --profile atlas-admin --output json atlas projects list
```

CI 如需为同一个 profile 保存凭据，注入 `MONGODB_ATLAS_CLIENT_ID` 和 `MONGODB_ATLAS_CLIENT_SECRET`，用下面的 stdin 命令代替交互登录。如果只需执行一次查询，启用 Atlas 工具后，第二个示例可直接读取这两个环境变量。

```sh
printf '%s\n%s\n' "$MONGODB_ATLAS_CLIENT_ID" "$MONGODB_ATLAS_CLIENT_SECRET" | mongodb-cli --profile atlas-admin auth login --atlas --credentials-stdin
```

```sh
mongodb-cli --output json atlas projects list
```

可管理组织、项目、集群、IP 访问列表、数据库用户、告警、区域、示例数据及 Stream Processing。分页列表用 `--page`、`--limit` 和 `meta.nextPage`。凭据保存在 profile 的 Atlas 条目中，`auth logout --atlas` 可移除。

`clusters create`、`create-free`、`db-users create` 和 `clusters connect` 会尝试将本机公网 IP 加入项目访问列表；条目不会自动删除。`clusters connect` 还会创建临时数据库用户（默认 4 小时），验证后保存新 profile。用 `clusters disconnect <profile> --yes` 可删除临时用户及 profile。以下为命令语法索引：

```text
atlas orgs list [--limit 10] [--page 1] [--include-count]
atlas projects list [--org-id ID] [--limit 10] [--page 1] [--include-count]
atlas projects create <name> --org-id ID --yes
atlas clusters list [--project-id ID]
atlas clusters inspect <cluster> --project-id ID
atlas clusters pause|resume <cluster> --project-id ID --yes
atlas clusters create <cluster> --project-id ID --provider aws|gcp|azure --region R [--region R]... [--type replicaset|sharded]
    [--instance-size m10..m80] [--compute-autoscaling on|off] [--disk-size-gb N] [--mongodb-version 7.0|8.0|latest]
    [--backup off|snapshot|continuous] [--termination-protection] [--encryption-at-rest-provider aws|azure|gcp|none] --yes
atlas clusters create-free <cluster> --project-id ID [--region US_EAST_1] --yes
atlas clusters upgrade <cluster> --project-id ID [--target-tier flex|m10..m80] [--compute-autoscaling on|off]
    [--min-instance-size m10..m80] [--max-instance-size m10..m200] [--provider NAME] [--region R] --yes
atlas clusters advisor <cluster> --project-id ID [--operation suggested-indexes|drop-index-suggestions|slow-query-logs|schema-suggestions]...
    [--since RFC3339] [--namespace db.coll]...
atlas clusters connect <cluster> --project-id ID --save-profile NAME [--access read-only|read-write]
    [--connection-type standard|private|private-endpoint] [--user-lifetime-hours 4] --yes
atlas clusters disconnect <saved-profile> --yes
atlas access-list list --project-id ID
atlas access-list add --project-id ID [--ip IPV4]... [--cidr CIDR]... [--current-ip] [--comment TEXT] --yes
atlas db-users list --project-id ID
atlas db-users create <username> --project-id ID --role ROLE[@DB[.COLLECTION]]... [--cluster NAME]... [--password-stdin] --yes
atlas alerts list --project-id ID [--status open|tracking|closed] [--limit 10] [--page 1] [--include-count]
atlas regions list --provider aws|gcp|azure
atlas sample-data load <cluster> --project-id ID --yes
atlas sample-data status <job-id> --project-id ID
atlas streams workspaces list --project-id ID [--limit 20] [--page 1] [--detailed]
atlas streams workspaces inspect <workspace> --project-id ID [--detailed]
atlas streams workspaces create <workspace> --project-id ID --cloud-provider aws|gcp|azure --region R
    [--tier sp2|sp5|sp10|sp30|sp50] [--no-sample-data] --yes
atlas streams workspaces update <workspace> --project-id ID [--region R] [--tier T] --yes
atlas streams workspaces delete <workspace> --project-id ID --yes
atlas streams connections list <workspace> --project-id ID [--limit 20] [--page 1] [--detailed]
atlas streams connections inspect <workspace> <connection> --project-id ID [--detailed]
atlas streams connections create <workspace> <connection> --project-id ID
    --type kafka|cluster|s3|https|aws-kinesis-data-streams|aws-lambda|schema-registry|sample [--config-file PATH|-] --yes
atlas streams connections update <workspace> <connection> --project-id ID --config-file PATH|- --yes
atlas streams connections delete <workspace> <connection> --project-id ID --yes
atlas streams processors list <workspace> --project-id ID [--limit 20] [--page 1] [--detailed]
atlas streams processors inspect <workspace> <processor> --project-id ID [--detailed]
atlas streams processors diagnose <workspace> <processor> --project-id ID
atlas streams processors create <workspace> <processor> --project-id ID --pipeline JSON|--file PATH|-
    [--dlq-connection C --dlq-db DB --dlq-coll COLL] [--tier T] [--autoscaling on|off] [--min-tier T] [--max-tier T] [--start] --yes
atlas streams processors start <workspace> <processor> --project-id ID [--tier T] [--autoscaling on|off] [--min-tier T] [--max-tier T]
    [--no-resume-from-checkpoint] [--start-at-operation-time ISO8601] --yes
atlas streams processors modify <workspace> <processor> --project-id ID [--pipeline JSON|--file PATH|-]
    [--dlq-connection C --dlq-db DB --dlq-coll COLL] [--new-name NAME] [--tier T] [--autoscaling on|off] [--min-tier T] [--max-tier T] --yes
atlas streams processors stop|delete <workspace> <processor> --project-id ID --yes
atlas streams networking show --project-id ID [--cloud-provider aws|gcp|azure --region R]
atlas streams privatelink create --project-id ID --config-file PATH|- --yes
atlas streams privatelink delete <connection-id> --project-id ID --yes
atlas streams peering accept <peering-id> --project-id ID --requester-account-id ID --requester-vpc-id ID --yes
atlas streams peering reject|delete <peering-id> --project-id ID --yes
```

### 本地部署

`local deployments` 通过 Docker 运行 Atlas Local，需要 Docker Engine API 1.53+。以下示例会创建本地容器，最后一条命令会删除它：

```sh
mongodb-cli --output json local deployments create dev
mongodb-cli --output json local deployments list
mongodb-cli --output json local deployments connect dev --access read-write
mongodb-cli --profile dev --output json documents find app items
mongodb-cli --output json local deployments delete dev --yes
```

默认镜像标签为 `preview`，每次创建都拉取镜像并等待健康，默认超时 600 秒。MongoDB 以随机端口绑定到 `127.0.0.1`，不启用认证；容器重启后端口可能变化。`connect` 会保存连接 profile，覆盖已有连接需 `--yes`。删除容器后匿名数据卷仍会保留。使用非默认 Docker 套接字时，请指定 `DOCKER_HOST`。

### 检索知识库

```sh
mongodb-cli --output json knowledge sources
mongodb-cli --output json knowledge search "vector search pre-filters" --limit 3 --source devcenter
```

`knowledge sources` 列出来源和版本。`knowledge search` 默认返回 5 条，`--limit` 范围为 1–100；可重复传入 `--source NAME[@VERSION]`。知识库请求无需凭据，返回的文本是第三方资料。

## Agent Skills 和插件

默认安装到共享目录 `~/.agents/skills/` 和 Claude Code 的 `~/.claude/skills/`。`all` 与 `both` 都只选这两处。设置 `CLAUDE_CONFIG_DIR` 后，Claude 副本改用该目录下的 `skills/`。`skill` 和 `skills` 两种命令写法都可用。

```sh
mongodb-cli skills targets
mongodb-cli skills install --target agents --dry-run
mongodb-cli skills install --target agents
mongodb-cli skills install --target trae-cn
mongodb-cli skills install --dir "$PWD/.agents/skills"
mongodb-cli skills status --dir "$PWD/.agents/skills" --check --json
```

在 CI 中加上 `--check`。所有选中的 Skill 都是 `current` 时返回 0。只要有一项缺失、内容不同或不可读，就返回 1 并保留完整报告。省略该选项时，检查完成仍返回 0。状态检查、安装和预览的报告请保存到托管文件之外。

- `agents`、`codex`、`cursor`、`gemini`、`copilot`、`opencode`、`kimi` 和 `qwen` 等名称共用一个目录。其他读取该目录的本地 Agent 也能看到这些文件。`skills targets` 列出每个名称和解析后的根目录，不检测客户端是否已安装。
- `claude`、`antigravity`、`trae`、`trae-cn`、`codebuddy`、`hermes`、`qoder`、`windsurf` 各用专属目录。按需指定，避免在同一客户端中重复加载。
- `--dir ROOT` 只写指定根目录下的 `<Skill 名>/`，可以使用相对路径。不要同时传 `--target`。检查或更新自定义目录时需再次指定该路径。
- `skills install --dry-run` 只比较文件，JSON 命令名为 `skills.plan`。确认差异后，去掉 `--dry-run` 执行安装。安装会替换有改动的托管文件，保留额外文件。`current` 只说明内容匹配，更新后请重新加载 Agent。

随包版本写在 `metadata.cli-version` 中，旧副本的顶层 `version` 仍可读取。

共享目标带有 `agents/openai.yaml`。专属目录和自定义目录省略此文件。共享和 Claude 目录重合时，请拆分路径或只选择一个目标。

程序内嵌九个 Skill：

| Skill | 用途 |
| --- | --- |
| `mongodb-cli` | CLI 命令、profile、安全规则、JSON 输出与退出码 |
| `mongodb-cli-natural-language-querying` | 将自然语言转换为查询和聚合管道 |
| `mongodb-cli-query-optimizer` | 用 explain 和 Performance Advisor 排查慢查询并建议索引 |
| `mongodb-cli-schema-design` | 用真实数据验证 schema 设计 |
| `mongodb-cli-search-and-ai` | Atlas Search、向量检索、自动嵌入与混合检索 |
| `mongodb-cli-connection` | 驱动连接池与超时设置 |
| `mongodb-cli-setup` | 配置 profile、凭据存储、Atlas 凭据及本地部署 |
| `mongodb-cli-atlas-stream-processing` | Atlas Stream Processing 的工作区、连接和处理器 |
| `mongodb-cli-qe-size-estimation` | 估算 Queryable Encryption 的存储和内存用量 |

运行 `mongodb-cli skills show` 可离线阅读随包指南。

### 检查 Skill 和版本

```sh
mongodb-cli skills status --target codex --output json
mongodb-cli skills status --target claude --output json
```

`skills status` 离线核对受管文件，列出版本、改动、缺失和不可读文件。退出 0 表示检查完成，脚本仍需查看各项状态。更新后重新加载 Agent。`doctor` 的 `package`、`skill` 是信息项，可用 `--no-update-check` 跳过 GitHub 请求。`MONGODB_CLI_RELEASE_API` 可指定可信镜像，`MONGODB_CLI_SKILL` 表示已载入的 Skill 版本。

### 安装到目标 Agent

```sh
# 默认安装到 Codex 和 Claude Code
mongodb-cli skills install
# 安装到共享目录
mongodb-cli skills install --target codex
# 只安装到 Claude Code
mongodb-cli skills install --target claude
```

安装无需连接数据库，可重复执行。默认安装到 Codex 的 `~/.agents/skills` 和 Claude Code 的 `~/.claude/skills`，后者遵从 `CLAUDE_CONFIG_DIR`。已有受管文件会更新，返回 `installed`、`updated` 或 `unchanged`。八个专项 Skill 改编自 [MongoDB Agent Skills](https://github.com/mongodb/agent-skills)。使用官方 MCP 集成时，可选官方 MongoDB 插件。

也可通过插件安装。Codex：

```sh
codex plugin marketplace add /absolute/path/to/mongodb-cli
```

Claude Code：

```text
/plugin marketplace add /absolute/path/to/mongodb-cli
/plugin install mongodb-cli@mongodb-cli
```

## Shell 补全

要让新开的 zsh 都能用 Tab 补全，先把脚本保存到自己的补全目录：

```zsh
mkdir -p ~/.zsh/completions && mongodb-cli completion zsh --out-file ~/.zsh/completions/_mongodb-cli
```

如果这个目录还没加入 `fpath`，在 `${ZDOTDIR:-$HOME}/.zshrc` 里加入下面这行，放在已有的 `compinit` 或调用它的框架之前：

```zsh
fpath=(~/.zsh/completions $fpath)
```

如果启动文件还没有初始化补全，就在下一行加上 `autoload -Uz compinit && compinit`。新开 zsh，输入 `mongodb-cli profile li` 再按 Tab，应补全为 `list`。如果缓存漏掉了新脚本，在这个终端运行一次 `autoload -Uz compinit && compinit` 即可刷新。升级 CLI 或修改 Atlas 工具开关后，重新生成脚本。脚本只包含已启用的命令和选项。

只想在当前 zsh 临时使用时，执行 `autoload -Uz compinit && compinit`，再执行 `source <(mongodb-cli completion zsh)`。也支持为 bash、fish、powershell 和 elvish 生成脚本。

补全说明默认使用英文。在 `mongodb-cli init` 中可以选择英文或中文，也可以随时运行 `mongodb-cli config set language zh` 切换到中文。用 `en` 切回英文，用 `mongodb-cli config show` 查看当前设置。该设置适用于此 CLI 的所有 profile。

zsh 从本地读取已保存的 profile 名称，按 Tab 时不会访问数据库。

## MongoDB MCP 工具映射

CLI 提供与 [MongoDB MCP server](https://github.com/mongodb-js/mongodb-mcp-server) 3.0.5 的 53 个工具对应的命令。每个 profile 可独立配置读写与安全策略。工具名也可用于禁用和确认列表。

| MongoDB 工具 | mongodb-cli 命令 |
| --- | --- |
| `connect` | `profile add` 和 `auth login`（或 `MONGODB_URI`），用 `--profile` 选择 |
| `list-connections` | `profile list` |
| `disconnect` | 每条命令自行打开并关闭连接；`auth logout` 删除已保存的连接串 |
| `list-databases` | `databases list` |
| `db-stats` | `databases stats` |
| `drop-database` | `databases drop` |
| `aggregate-db` | `databases aggregate` |
| `list-collections` | `collections list` |
| `collection-schema` | `collections schema` |
| `collection-storage-size` | `collections stats` |
| `create-collection` | `collections create` |
| `rename-collection` | `collections rename` |
| `drop-collection` | `collections drop` |
| `collection-indexes` | `indexes list --type classic\|search\|all` |
| `create-index` | `indexes create --type classic\|search\|vector-search` |
| `drop-index` | `indexes drop --type classic\|search` |
| `find` | `documents find` |
| `count` | `documents count` |
| `aggregate` | `documents aggregate` |
| `export` | `documents export` |
| `insert-many` | `documents insert` |
| `update-many` | `documents update` |
| `delete-many` | `documents delete` |
| `explain` | `explain find`, `explain aggregate`, `explain count` |
| `mongodb-logs` | `server logs` |

| Atlas 工具 | mongodb-cli 命令 |
| --- | --- |
| `atlas-list-orgs` | `atlas orgs list` |
| `atlas-list-projects` | `atlas projects list` |
| `atlas-create-project` | `atlas projects create` |
| `atlas-list-clusters` | `atlas clusters list` |
| `atlas-inspect-cluster` | `atlas clusters inspect` |
| `atlas-create-cluster` | `atlas clusters create` |
| `atlas-create-free-cluster` | `atlas clusters create-free` |
| `atlas-pause-resume-cluster` | `atlas clusters pause`, `atlas clusters resume` |
| `atlas-upgrade-cluster` | `atlas clusters upgrade` |
| `atlas-get-performance-advisor` | `atlas clusters advisor` |
| `atlas-connect-cluster` | `atlas clusters connect` （清理用 `atlas clusters disconnect`） |
| `atlas-inspect-access-list` | `atlas access-list list` |
| `atlas-create-access-list` | `atlas access-list add` |
| `atlas-list-db-users` | `atlas db-users list` |
| `atlas-create-db-user` | `atlas db-users create` |
| `atlas-list-alerts` | `atlas alerts list` |
| `atlas-get-regions` | `atlas regions list` |
| `atlas-load-sample-dataset` | `atlas sample-data load`, `atlas sample-data status` |
| `atlas-streams-discover` | `atlas streams workspaces\|connections\|processors list\|inspect`, `atlas streams processors diagnose`, `atlas streams networking show` |
| `atlas-streams-build` | `atlas streams workspaces\|connections\|processors create`, `atlas streams privatelink create` |
| `atlas-streams-manage` | `atlas streams processors start\|stop\|modify`, `atlas streams workspaces update`, `atlas streams connections update`, `atlas streams peering accept\|reject` |
| `atlas-streams-teardown` | `atlas streams workspaces\|connections\|processors delete`, `atlas streams privatelink delete`, `atlas streams peering delete` |

| Atlas Local 与知识库工具 | mongodb-cli 命令 |
| --- | --- |
| `atlas-local-list-deployments` | `local deployments list` |
| `atlas-local-create-deployment` | `local deployments create` |
| `atlas-local-delete-deployment` | `local deployments delete` |
| `atlas-local-connect-deployment` | `local deployments connect` （保存为 profile） |
| `list-knowledge-sources` | `knowledge sources` |
| `search-knowledge` | `knowledge search` |

与 MCP 对照使用时，注意 CLI 默认只读、写入过滤条件须显式提供，Atlas 等 28 个扩展工具默认关闭。查询可用 offset 翻页，日志取最近记录；数据库级聚合拒绝以 `$changeStream` 开头的无界游标。输出默认使用 relaxed Extended JSON。私有 MongoDB CA 可通过连接串的 `tlsCAFile` 指定。

## 退出码与兼容性

| 码 | 含义 |
|---:|---|
| 0 | 成功 |
| 2 | 参数或 JSON 无效，或缺少必要的 `--yes` |
| 3 | 配置、认证、授权失败，或操作被安全规则拒绝 |
| 4 | 网络或超时错误，包括 Docker 不可达 |
| 5 | 服务端拒绝，例如重复键、无效选项或 Atlas 4xx |
| 6 | 暂时性服务端故障、Atlas 429 或 5xx |
| 7 | 功能不受支持、响应过大或不兼容 |

CLI 使用官方 MongoDB Rust 驱动 3.x 和 rustls。端到端测试使用 MongoDB；Atlas 管理测试使用本地模拟服务。单主机 URI 未指定副本集等选项时使用直连；需要发现和故障转移时请设置 `replicaSet`。Search 功能依赖支持 Atlas Search 的部署，读取服务器日志需要相应权限。导出文件可能包含业务或个人数据。

[变更记录](CHANGELOG.md) · [贡献指南](CONTRIBUTING.md) · [发布指南](docs/releasing.md) · [贡献者](CONTRIBUTORS.md)

## 离线预览与文件导出

请为 `--out` 或 `--out-file` 指定普通文件，避开配置、配置锁和托管凭据。从 0.14.0 起，`documents export` 仅接受正整数限制。要导出全部匹配文档，请从脚本中移除 `--limit 0`。

documents find 导出指定页。用 documents export app events --out-file events.json 可以流式导出全部匹配文档。

离线生成请求计划。

```sh
mongodb-cli --dry-run documents find app events --limit 20 --out-file plan.json
```

配置连接后，执行实际查询并保存结果。

```sh
mongodb-cli documents find app events --limit 20 --out-file result.json
```

Tab 补全配置见[Shell 补全](#shell-补全)。

## 许可证

本项目的原创代码和文档采用 [MIT 许可证](LICENSE)。上游代码及第三方组件保留各自原有的许可和版权声明。

从 MongoDB Agent Skills 改编的八个专项 Skill 保留 Apache-2.0 许可。安装时，声明文件与主 Skill 一同放在 `mongodb-cli` 目录。详见[第三方许可声明](plugins/mongodb-cli/skills/mongodb-cli/THIRD_PARTY_NOTICES.md)。
