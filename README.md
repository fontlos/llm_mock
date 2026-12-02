# LLM Mock

LLM Mock 是一个基于 Rust + Salvo + Turso 的 LLM 模拟测试工具.

为 LLM 记忆层 [Micraow/CoMem](https://github.com/Micraow/CoMem) 提供可控, 可复现的测试后端

- 支持 OpenAI Chat Completions 或 Anthropic Message 协议的 API 请求与响应, 包括 Reasoning 块和 Tool Call 调用, 支持流式输出. 可直接接入支持的 Agent 框架
- 内嵌静态 HTML, CSS, JS 供一个 dashboard 用于配置
- 默认监听 `0.0.0.0:8000`, 默认数据库 `data/llm_mock.db`, 详见 `llm_mock -h`

## Example

启动服务

```bash
llm_mock -a 127.0.0.1
```

新建规则, 或直接通过 `http://127.0.0.1:8000` 的 DashBoard

```bash
curl -s -X POST http://127.0.0.1:8000/api/rules -H 'content-type: application/json' -d '{
  "name": "测试",
  "priority": 10,
  "protocol": "openai",
  "model_pattern": "GPT-*",
  "last_user_contains": "你是什么",
  "reasoning_text": "用户可能想知道我是什么模型",
  "response_text": "我是 LLM Mock 模拟的 GPT 系列模型",
  "tool_calls": [{"name": "memory_search", "arguments": {"query": "模型"}}],
  "stop_kind": "tool_calls"
}'
```

测试响应, 或直接在支持 OpenAI Chat Completions (或 Anthropic Message) 协议的 Agent 框架接入 `http://127.0.0.1:8000/v1`

```bash
curl http://127.0.0.1:8000/v1/chat/completions -H "Content-Type: application/json" -d '{
  "model": "GPT-10",
  "messages": [
    {"role": "user", "content": "你是什么模型"}
  ],
  "thinking": {"type": "enabled"},
  "reasoning_effort": "high",
  "stream": false
}'
```

多轮调用示例见 [`example_rule.json`](./example_rule.json)

## Mock Rule

| 字段 | 作用 |
| --- | --- |
| `name` | 备注名, 不参与匹配 |
| `enabled` | 开关 |
| `priority` | 优先级, 越大越先被检查; 同权重按 `id` 升序 |
| `protocol` | `any` / `openai` / `anthropic` |
| `model_pattern` | glob (只支持 `*` 与 `?`, 大小写不敏感), 匹配请求里的 `model` |
| `last_user_contains` | 非空时, 最后一条真正的 user 消息要包含该子串; 不会匹配历史轮次与工具结果 |
| `head_user_contains` | 非空时, 第一条 user 消息要包含该子串; 用于锁定整段对话的链头 |
| `turn_index` | 用户轮次, 从 0 开始, `-1` 表示不限 |
| `step_index` | 当前用户轮次内已完成的工具步数, 每轮从 0 重新开始, `-1` 表示不限 |
| `last_tool_name` | 当前轮次内上一步执行的工具名 glob, 空串表示不限; 不会读到上一轮的工具 |
| `message_count_min` / `message_count_max` | 非 system 消息数区间, `message_count_max = -1` 表示不限 |
| `headers_contains` | JSON 对象字符串, 所有 header 名 (大小写不敏感) 与值子串都命中才匹配, `{}` 表示不限 |
| `delay_ms` | 命中后延迟毫秒数 |
| `error_status` / `error_message` | 非 0 时注入该 HTTP 状态码, 空消息使用默认文案 |
| `response_text` | 返回的正文 |
| `reasoning_text` | 思考内容, 空串表示不输出; OpenAI 渲染为 `reasoning_content`, Anthropic 渲染为 `thinking` 块 |
| `tool_calls` | JSON 数组, 如 `[{"name":"function_name","arguments":{"arg0":"value0"}}]` |
| `stop_kind` | `stop` / `tool_calls` / `length`, 渲染时再翻译成各协议字段 |

`response_text`, `reasoning_text` 与工具参数字符串支持 `{{model}}` / `{{last_user}}` / `{{now}}`, 单遍替换, 未知变量原样保留.

## 链式多轮

Agent 执行 `tool_calls` 后会带着工具结果再请求一次. `step_index` 只统计**当前用户轮次**内已完成的工具步, 每条新 user 消息都会让它回到 0.:

| 步骤 | `step_index` | `last_tool_name` | 行为 |
| --- | --- | --- | --- |
| 0 | 0 | 空 | 返回工具调用, `stop_kind = tool_calls` |
| 1 | 1 | 第一步的工具名 | 返回下一步工具调用, `stop_kind = tool_calls` |
| 2 | 2 | 第二步的工具名 | 返回最终文本, `stop_kind = stop` |

需要区分不同轮次或不同任务时, 使用 `turn_index` (0 开始) 或 `last_user_contains`

超出链的轮次不会命中规则, 会得到默认回复并 `stop`, 不会无限循环. 同一请求重试始终命中同一步, 不依赖 Mock 端会话状态.

## HTTP API

| 方法 | 路径 | 说明 |
| --- | --- | --- |
| GET | `/api/health` | 健康检查, 返回版本与运行时长 |
| GET | `/api/rules` | 规则列表 (按 priority 降序) |
| POST | `/api/rules` | 新建规则 |
| GET | `/api/rules/export` | 导出全部规则 (JSON, 不含 id) |
| POST | `/api/rules/import` | 导入规则 (追加, 事务批量写入) |
| GET | `/api/rules/<id>` | 单条规则 |
| PUT | `/api/rules/<id>` | 全量更新 |
| PATCH | `/api/rules/<id>` | 部分更新 (常用 `enabled` 开关) |
| DELETE | `/api/rules/<id>` | 删除 |
| POST | `/v1/chat/completions` | OpenAI 兼容 (含 `stream`) |
| GET | `/v1/models` | OpenAI 兼容模型列表 |
| POST | `/v1/messages` | Anthropic 兼容 (含 `stream`) |
| GET | `/` | Dashboard |

## Project Structure

- `src`: Rust 后端
  - `main.rs`: 入口, 装配 CLI, 日志, 数据库, 路由, Server
  - `cli.rs`: 命令行参数
  - `error.rs`: 错误处理
  - `state.rs`: 全局 `AppState`
  - `web.rs`: rust-embed 静态资源
  - `db/`: 数据库层
    - `migrations.rs`: 建表与迁移
    - `models.rs`: `Rule` / `RuleInput` / `RulePatch` 数据模型
    - `rules.rs`: 规则 CRUD SQL
  - `protocol/`: 协议层
    - `ir.rs`: 统一中间表示 `ChatInput` / `ChatOutput`
    - `openai.rs`: OpenAI 请求解析与响应渲染 (含流式, `/v1/chat/completions`, `/v1/models`)
    - `anthropic.rs`: Anthropic 请求解析与响应渲染 (含流式, `/v1/messages`)
  - `engine/`: 引擎层
    - `matching.rs`: glob 与场景条件匹配
    - `pipeline.rs`: 请求 -> 规则 -> 延迟/错误注入 -> 响应
    - `template.rs`: 模板变量渲染
  - `api/`: HTTP 路由
    - `admin.rs`: `/api/*` 管理接口
    - `openai.rs`, `anthropic.rs`: 两个协议的兼容接口
    - `health.rs`: `/api/health` 健康检查
- `web`: 静态 Web Dashboard
