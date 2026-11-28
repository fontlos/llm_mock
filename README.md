# LLM Mock

LLM Mock 是一个基于 Rust + Salvo + Turso 的 LLM 模拟测试工具.

为 LLM 记忆层 https://github.com/Micraow/CoMem 提供可控, 可复现的测试后端

- 支持 OpenAI 和 Anthropic 格式的 API 请求与响应, 包括工具调用. 支持流式输出
- 内嵌静态 HTML, CSS, JS 供一个 dashboard 用于配置
- 默认监听 `0.0.0.0:8000`, 默认数据库 `data/llm_mock.db`, 详见 `llm_mock -h`

## Project Structure

- `src`: Rust 后端
  - `main.rs`: 入口, 装配 CLI, 日志, 数据库, 路由, Server
  - `cli.rs`: 命令行参数
  - `error.rs`: 错误处理
  - `state.rs`: 全局 `AppState`
  - `web.rs`: rust-embed 静态资源
  - `db/`: 数据库层
    - `migrations.rs`: 建表与迁移
    - `models.rs`: 数据模型
    - `repo.rs`: 规则 CRUD SQL
  - `protocol/`: 协议层
    - `ir.rs`: 统一中间表示 `ChatInput` / `ChatOutput`
    - `openai.rs`: OpenAI 请求解析与响应渲染 (含流式, `/v1/chat/completions`, `/v1/models`)
    - `anthropic.rs`: Anthropic 请求解析与响应渲染 (含流式, `/v1/messages`)
  - `engine/`: 引擎层
    - `matching.rs`: 简单 glob 匹配
    - `engine.rs`: 请求 -> 规则 -> 响应
  - `api/`: HTTP 路由
    - `admin.rs`: `/api/*` 管理接口
    - `openai.rs`, `anthropic.rs`: 两个协议的兼容接口
    - `health.rs`: `/api/health` 健康检查
- `web`: 静态 Web Dashboard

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
