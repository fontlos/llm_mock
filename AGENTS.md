# AGENTS.md

## Project Info

LLM Mock 是一个基于 Rust + Salvo + Turso 的 LLM 模拟测试工具.

- 需要支持 OpenAI 和 Anthropic 格式的 API 请求与响应, 包括工具调用. 支持流式输出
- 通过直接内嵌静态 HTML, CSS, JS 供一个 dashboard 用于配置, 通过 Turso 嵌入式数据库存储数据
- 定位: 为 LLM 客户端 (如 https://github.com/Micraow/CoMem) 提供可控, 可复现的测试后端
- 默认监听 `0.0.0.0:8698`, 默认数据库 `data/llm_mock.db` (可用 `--db` 覆盖)

## Project Status

阶段计划详见 `docs/plan.md`, 完成一项要在两处同时勾选.

- [x] 第一阶段: 框架 + 固定响应 + dashboard 配置 (当前)
- [ ] 第二阶段: 流式输出分片
- [ ] 第三阶段: 请求日志与观测
- [ ] 第四阶段: 场景能力 (条件匹配 / 延迟 / 错误注入 / 多轮)
- [ ] 第五阶段: 测试与发布

## Project Structure

- `src`: Rust 后端
  - `main.rs`: 入口, 装配 CLI, 日志, 数据库, 路由, Server
  - `cli.rs`: 命令行参数
  - `error.rs`: 统一错误类型 `AppError` 与协议错误响应
  - `state.rs`: 全局 `AppState` (数据库句柄, 启动时间)
  - `web.rs`: rust-embed 静态资源与前端路由兜底
  - `db/`: 数据库层
    - `migrations.rs`: 建表语句与 schema 版本
    - `models.rs`: `Rule` 等数据模型 (`serde` 双向)
    - `repo.rs`: 规则 CRUD, 直接写 SQL
  - `protocol/`: 协议层
    - `ir.rs`: 统一中间表示 `ChatInput` / `ChatOutput`
    - `openai.rs`: OpenAI 请求解析 (`/v1/chat/completions`, `/v1/models`)
    - `anthropic.rs`: Anthropic 请求解析 (`/v1/messages`)
    - `render.rs`: 由 `ChatOutput` 渲染各协议响应体与流式事件
  - `engine/`: 引擎层
    - `matching.rs`: 简单 glob 匹配, 选规则
    - `engine.rs`: 请求 -> 规则 -> 响应 的编排
  - `api/`: HTTP 路由
    - `admin.rs`: `/api/*` 管理接口
    - `openai.rs`, `anthropic.rs`: 两个协议的兼容接口
    - `health.rs`: `/api/health`
- `web`: 静态 Web Dashboard, 可通过 CDN 引入 Tailwind CSS 等
  - `index.html`, `app.js`, `style.css`
- `docs`: 设计与阶段计划
- `data`: 运行时生成的数据库目录, 不入库

## Dependency Rules

- 允许直接使用: `salvo` / `turso` / `serde` / `serde_json` / `clap` / `tokio` / `tracing` / `tracing-subscriber` / `rust-embed`
- 新增依赖必须在 commit message 中写明理由与替代方案
- 禁止引入 ORM 与迁移框架, 直接写 SQL
- 禁止引入正则引擎, 条件匹配使用内置 glob (`engine::matching::glob_match`)
- 禁止在 `web/` 引入打包工具或 node 依赖, 只允许 CDN 与原生 JS
- 禁止引入 `thiserror` / `anyhow`, 错误统一用 `error::AppError` 手写实现

## Data & DB

- 数据库文件默认 `data/llm_mock.db`, 目录不存在时启动自动创建
- schema 只增不改: 新表用 `CREATE TABLE IF NOT EXISTS`, 改动写入 `migrations.rs` 的新条目并升 `SCHEMA_VERSION`
- `rules.stop_kind` 使用中立值 `stop` / `tool_calls` / `length`, 渲染时再映射到各协议的 `finish_reason` / `stop_reason`
- `rules.protocol` 取值 `any` / `openai` / `anthropic`; `rules.tool_calls` 存 JSON 数组

## HTTP API

| 方法 | 路径 | 说明 |
| --- | --- | --- |
| GET | `/api/health` | 健康检查, 返回版本与运行时长 |
| GET | `/api/rules` | 规则列表 (按 priority 降序) |
| POST | `/api/rules` | 新建规则 |
| GET | `/api/rules/<id>` | 单条规则 |
| PUT | `/api/rules/<id>` | 全量更新 |
| PATCH | `/api/rules/<id>` | 部分更新 (常用 `enabled` 开关) |
| DELETE | `/api/rules/<id>` | 删除 |
| POST | `/v1/chat/completions` | OpenAI 兼容 (含 `stream`) |
| GET | `/v1/models` | OpenAI 兼容模型列表 |
| POST | `/v1/messages` | Anthropic 兼容 (含 `stream`) |
| GET | `/` | Dashboard |

## Coding Style

- 注释用**中文 + 英文标点**, 所有标点符号均使用英文标点
- 潜在问题, 临时 hack, 待验证取舍必须用 `TODO` 标记, 并写原因, 替换条件
- 请求处理函数内禁止 `unwrap` / `expect` / `panic!`, 所有失败走 `AppError`
- 模块边界: `api -> engine -> db / protocol` 单向依赖, `db` 不得依赖 `api`
- `salvo` handler 统一签名为 `async fn(req: &mut Request, res: &mut Response)`, 自行写响应, 不依赖 `Writer`
- 时间统一存 Unix 秒 (`i64`)
- `cargo fmt` 后字符宽度保持默认; 字符串模板不要手写超长行

## Build and Test

- Check: `cargo check`
- Lint: `cargo clippy --all-targets -- -D warnings`
- Format: `cargo fmt`
- Test: `cargo test`
- Run: `cargo run -- -a 127.0.0.1`
- 冒烟: `curl -s http://127.0.0.1:8698/api/health`

## Docs

- `docs/plan.md`: 阶段计划与验收标准, 阶段完成后勾选并补充偏差说明
- 协议兼容性以官方文档为准, 精简字段即够用, 不要做全字段镜像

## Never

- 不要直接提交到 `main` 分支
- 不要 `git stash`
- 多 agent 并发时不要切换分支
- 不要把临时文件, 调试输出, 草稿提交进仓库, 也不要让它们长期驻留工作区
- 不要把 `data/` 下的数据库文件提交进仓库

## Commit

- 格式: `type(scope): description`
- 类型: `feat` / `fix` / `docs` / `style` / `refactor` / `test` / `chore`
- 只 commit 自己修改的文件, 不要顺手提交别人的改动
- 一个 commit 对应一个主题, 阶段完成可单独提交

## 多 Agent 并发

- 禁止 `git stash`
- 禁止切换分支
- 只 commit 自己修改的文件
- 如果发现工作区有他人未提交改动, 不要覆盖, 回滚. 先确认归属
