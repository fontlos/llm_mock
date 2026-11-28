# 阶段计划

本文件与 `AGENTS.md` 的 Project Status 保持同步. 每个阶段完成后勾选, 并记录与计划的偏差.

## 阶段一: 框架 + 固定响应 + Dashboard (已完成)

目标: 服务能启动, 能通过 dashboard 增删改查"固定响应规则", 两个协议的请求都能命中规则并返回固定内容.

- [x] 仓库基建: `.gitignore` 增加 `/data` 与数据库文件, 切到功能分支
- [x] 文档: 补充 `AGENTS.md`, 新增 `docs/plan.md`
- [x] 模块骨架: `cli` / `error` / `state` / `web` / `db` / `protocol` / `engine` / `api`
- [x] 数据库层: `data/llm_mock.db` 自动建库建表, `rules` 表 + CRUD
- [x] 协议层: OpenAI 与 Anthropic 请求解析到统一 `ChatInput`, `ChatOutput` 渲染两种响应
- [x] 引擎: 按 `protocol` / `model_pattern` / `user_contains` / `enabled` 选规则, 匹配不到返回默认回复
- [x] API: `/api/health`, `/api/rules` 全套, `/v1/chat/completions`, `/v1/models`, `/v1/messages`
- [x] Dashboard: 内嵌静态页面, 列表 + 表单 + 开关 + 删除
- [x] 验收: `cargo fmt` / `cargo clippy --all-targets -- -D warnings` / `cargo test` 全绿, 并用 `curl` 跑通两个协议

验收标准:
- `cargo run -- -a 127.0.0.1` 后 `GET /api/health` 返回 200 JSON
- 新增规则后 `POST /v1/chat/completions` 返回规则文本, `finish_reason` 与工具调用正确
- `POST /v1/messages` 返回 Anthropic 结构 (`content` 数组, `stop_reason`, `usage`)
- 数据库文件在 `data/` 下生成且不进入 git

阶段一偏差记录: 流式已经在阶段一落地 (单块), 阶段二只做真正的分片与可配置间隔; `/v1/models` 从现有规则的 `model_pattern` 推导, 不单独建模型表.

## 阶段二: 流式输出

- [ ] OpenAI `stream=true`: `chat.completion.chunk` 事件 + `data: [DONE]`
- [ ] Anthropic `stream=true`: `message_start` / `content_block_start` / `content_block_delta` / `content_block_stop` / `message_delta` / `message_stop`
- [ ] 按字符或词切成多块, 块间隔可配置
- [ ] 流式下工具调用分片 (`tool_calls` 的 `index` / `arguments` 增量)

## 阶段三: 请求日志与观测

- [ ] `request_logs` 表: 时间, 协议, 模型, 命中规则, 请求体摘要, 响应摘要, 耗时
- [ ] dashboard 增加日志页与清空按钮
- [ ] `GET /api/logs` 分页接口

## 阶段四: 场景能力

- [ ] 规则条件增强: 工具名匹配, header 匹配, 消息条数区间
- [ ] 延迟注入与错误注入 (指定状态码, 协议错误体)
- [ ] 多轮脚本: 同一条规则按第 N 次命中返回不同响应
- [ ] 模板变量: `{{model}}` / `{{last_user}}` / `{{now}}`
- [ ] 规则导入导出 (JSON)

## 阶段五: 测试与发布

- [ ] `salvo` test client 集成测试覆盖两个协议与 CRUD
- [ ] 并发与异常路径测试 (坏 JSON, 未知规则, 空消息)
- [ ] `cargo build --release` 产物说明与 README 完善
- [ ] 可选: Dockerfile

## 已知取舍

- 阶段一只做"单块"流式: 一次性把完整内容作为一条 `data:` 事件发出, 目的是先跑通协议外壳, 真正的分片在阶段二
- 全局状态用 `OnceLock`, 不用 `salvo` 的 `affix-state` 特性, 避免多引一个特性开关; 代价是测试需要串行初始化
- 不做完整的协议字段镜像, 只覆盖 `CoMem` 这类客户端实际会读的字段
- 协议渲染不单独成文件: 各协议的请求解析与响应渲染 (含流式) 收在 `protocol/openai.rs` / `protocol/anthropic.rs` 里. 两边几乎没有共享代码, 阶段二的流式分片也各按协议演进; 若真出现跨协议共用逻辑 (如文本切片), 再抽到 `protocol/ir.rs` 或新增小模块, 现在不预建
