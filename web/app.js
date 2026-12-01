const $ = (id) => document.getElementById(id);

const state = {
  rules: [],
  health: null,
  logs: [],
  logTotal: 0,
  logLimit: 20,
  logOffset: 0,
};

function showError(message) {
  const hint = $("editor-error");
  hint.textContent = message;
  hint.classList.remove("hidden");
}

function clearError() {
  $("editor-error").classList.add("hidden");
}

async function api(path, options) {
  const response = await fetch(path, {
    headers: { "content-type": "application/json" },
    ...options,
  });
  const text = await response.text();
  let body = null;
  if (text) {
    try {
      body = JSON.parse(text);
    } catch (err) {
      throw new Error("响应不是 JSON: " + text.slice(0, 120));
    }
  }
  if (!response.ok) {
    const message = body?.error?.message || body?.error?.type || "请求失败";
    throw new Error(message + " (" + response.status + ")");
  }
  return body;
}

async function loadHealth() {
  try {
    const health = await api("/api/health");
    state.health = {
      version: health.version,
      ruleCount: health.rule_count,
      uptimeSecs: health.uptime_secs,
      fetchedAt: Date.now(),
    };
    renderHealth();
  } catch (err) {
    state.health = null;
    $("health").textContent = "服务异常";
    $("health").className = "rounded bg-rose-900/40 px-2 py-1 text-rose-300";
  }
}

function renderHealth() {
  const health = state.health;
  if (!health) {
    return;
  }
  const elapsed = Math.max(0, Math.floor((Date.now() - health.fetchedAt) / 1000));
  $("health").textContent =
    "v" +
    health.version +
    " · 规则 " +
    health.ruleCount +
    " · 运行 " +
    (health.uptimeSecs + elapsed) +
    "s";
  $("health").className = "rounded bg-emerald-900/40 px-2 py-1 text-emerald-300";
}

async function loadRules() {
  const body = await api("/api/rules");
  state.rules = body.rules || [];
  renderRules();
}

function renderRules() {
  const tbody = $("rules-body");
  tbody.innerHTML = "";
  $("empty-hint").classList.toggle("hidden", state.rules.length > 0);

  for (const rule of state.rules) {
    const tr = document.createElement("tr");
    tr.className = "hover:bg-slate-900/60";

    tr.innerHTML =
      '<td class="px-3 py-2 text-slate-500">' +
      String(rule.id) +
      "</td>" +
      '<td class="px-3 py-2"></td>' +
      '<td class="px-3 py-2 text-slate-400">' +
      escapeHtml(rule.protocol) +
      "</td>" +
      '<td class="px-3 py-2 font-mono text-xs text-slate-400">' +
      escapeHtml(rule.model_pattern) +
      "</td>" +
      '<td class="px-3 py-2 text-slate-400">' +
      String(rule.priority) +
      "</td>" +
      '<td class="px-3 py-2"><span class="badge ' +
      (rule.enabled ? "badge-on" : "badge-off") +
      '">' +
      (rule.enabled ? "启用" : "停用") +
      "</span></td>" +
      '<td class="px-3 py-2"></td>';

    const nameCell = tr.children[1];
    nameCell.textContent = rule.name;
    if (rule.response_text) {
      nameCell.title = rule.response_text;
    }

    const actions = tr.children[6];
    actions.appendChild(
      button("编辑", "rounded border border-slate-700 px-2 py-1 text-xs hover:bg-slate-800", () =>
        openEditor(rule),
      ),
    );
    actions.appendChild(document.createTextNode(" "));
    actions.appendChild(
      button(
        rule.enabled ? "停用" : "启用",
        "rounded border border-slate-700 px-2 py-1 text-xs hover:bg-slate-800",
        () => toggleRule(rule),
      ),
    );
    actions.appendChild(document.createTextNode(" "));
    actions.appendChild(
      button("删除", "rounded border border-rose-800 px-2 py-1 text-xs text-rose-300 hover:bg-rose-950", () =>
        removeRule(rule),
      ),
    );

    tbody.appendChild(tr);
  }
}

function formatTime(seconds) {
  const date = new Date(Number(seconds) * 1000);
  if (Number.isNaN(date.getTime())) {
    return "-";
  }
  return date.toLocaleString("zh-CN", { hour12: false });
}

function parseSummary(raw) {
  if (!raw) {
    return null;
  }
  try {
    return JSON.parse(raw);
  } catch (err) {
    return null;
  }
}

function requestSummary(raw) {
  if (!raw) {
    return "-";
  }
  const summary = parseSummary(raw);
  if (!summary) {
    return raw;
  }
  const last = summary.last_role
    ? summary.last_role + ": " + (summary.last_text || "")
    : "";
  return (
    (summary.messages ?? 0) +
    " 条 / 工具 " +
    (summary.tools ?? 0) +
    (last ? " / " + last : "")
  );
}

function responseSummary(raw) {
  if (!raw) {
    return "-";
  }
  const summary = parseSummary(raw);
  if (!summary) {
    return raw;
  }
  const tools =
    Array.isArray(summary.tool_calls) && summary.tool_calls.length > 0
      ? " / 工具 " + summary.tool_calls.join(", ")
      : "";
  const reasoning = summary.reasoning ? " / 含思考" : "";
  return (summary.text || "") + reasoning + tools + " / " + (summary.stop || "");
}

function statusClass(status) {
  if (status >= 400) {
    return "text-rose-300";
  }
  if (status >= 300) {
    return "text-amber-300";
  }
  return "text-emerald-300";
}

function logCell(value, className) {
  const td = document.createElement("td");
  td.className = className;
  td.textContent = value;
  td.title = value;
  return td;
}

async function loadLogs() {
  const body = await api(
    "/api/logs?limit=" + state.logLimit + "&offset=" + state.logOffset,
  );
  state.logs = body.logs || [];
  state.logTotal = body.total || 0;
  renderLogs();
}

function renderLogs() {
  const tbody = $("logs-body");
  tbody.innerHTML = "";
  $("logs-empty").classList.toggle("hidden", state.logs.length > 0);

  const start = state.logTotal === 0 ? 0 : state.logOffset + 1;
  const end = Math.min(state.logOffset + state.logs.length, state.logTotal);
  $("log-range").textContent = start + "-" + end + " / " + state.logTotal;
  $("btn-log-prev").disabled = state.logOffset <= 0;
  $("btn-log-next").disabled =
    state.logOffset + state.logLimit >= state.logTotal;

  for (const log of state.logs) {
    const tr = document.createElement("tr");
    tr.className = "hover:bg-slate-900/60";
    const rule = log.rule_id
      ? "#" + log.rule_id + " " + (log.rule_name || "")
      : "未命中";
    const cells = [
      [formatTime(log.created_at), "whitespace-nowrap px-3 py-2 text-xs text-slate-500"],
      [log.protocol, "px-3 py-2 text-slate-400"],
      [log.model || "-", "px-3 py-2 font-mono text-xs text-slate-400"],
      [rule, "px-3 py-2 text-slate-400"],
      [String(log.status), "px-3 py-2 font-mono text-xs " + statusClass(log.status)],
      [log.duration_ms + " ms", "whitespace-nowrap px-3 py-2 text-xs text-slate-400"],
      [requestSummary(log.request_summary), "log-summary px-3 py-2 text-xs text-slate-400"],
      [responseSummary(log.response_summary), "log-response px-3 py-2 text-xs text-slate-300"],
    ];
    for (const [value, className] of cells) {
      tr.appendChild(logCell(value, className));
    }
    tbody.appendChild(tr);
  }
}

async function clearLogs() {
  if (!confirm("确定清空全部请求日志?")) {
    return;
  }
  try {
    await api("/api/logs", { method: "DELETE" });
    state.logOffset = 0;
    await loadLogs();
  } catch (err) {
    alert(err.message);
  }
}

function button(label, className, onClick) {
  const node = document.createElement("button");
  node.textContent = label;
  node.className = className;
  node.addEventListener("click", onClick);
  return node;
}

function escapeHtml(value) {
  return String(value ?? "").replace(/[&<>"']/g, (ch) => {
    return { "&": "&amp;", "<": "&lt;", ">": "&gt;", '"': "&quot;", "'": "&#39;" }[ch];
  });
}

function openEditor(rule) {
  clearError();
  $("editor-title").textContent = rule ? "编辑规则 #" + rule.id : "新建规则";
  $("rule-id").value = rule ? rule.id : "";
  $("f-name").value = rule ? rule.name : "";
  $("f-protocol").value = rule ? rule.protocol : "any";
  $("f-stop-kind").value = rule ? rule.stop_kind : "stop";
  $("f-model-pattern").value = rule ? rule.model_pattern : "*";
  $("f-priority").value = rule ? rule.priority : 0;
  $("f-user-contains").value = rule ? rule.user_contains : "";
  $("f-response-text").value = rule ? rule.response_text : "";
  $("f-reasoning-text").value = rule ? rule.reasoning_text : "";
  $("f-tool-calls").value = JSON.stringify(rule ? rule.tool_calls : [], null, 2);
  $("f-enabled").checked = rule ? rule.enabled : true;
  $("editor").classList.remove("hidden");
}

function closeEditor() {
  $("editor").classList.add("hidden");
}

function readForm() {
  let toolCalls;
  try {
    toolCalls = JSON.parse($("f-tool-calls").value || "[]");
  } catch (err) {
    throw new Error("工具调用不是合法 JSON: " + err.message);
  }
  if (!Array.isArray(toolCalls)) {
    throw new Error("工具调用必须是 JSON 数组");
  }
  return {
    name: $("f-name").value.trim(),
    enabled: $("f-enabled").checked,
    priority: Number($("f-priority").value) || 0,
    protocol: $("f-protocol").value,
    model_pattern: $("f-model-pattern").value.trim() || "*",
    user_contains: $("f-user-contains").value,
    response_text: $("f-response-text").value,
    reasoning_text: $("f-reasoning-text").value,
    tool_calls: toolCalls,
    stop_kind: $("f-stop-kind").value,
  };
}

async function saveRule(event) {
  event.preventDefault();
  clearError();
  let payload;
  try {
    payload = readForm();
  } catch (err) {
    return showError(err.message);
  }

  const id = $("rule-id").value;
  try {
    if (id) {
      await api("/api/rules/" + id, { method: "PUT", body: JSON.stringify(payload) });
    } else {
      await api("/api/rules", { method: "POST", body: JSON.stringify(payload) });
    }
    closeEditor();
    await Promise.all([loadRules(), loadHealth()]);
  } catch (err) {
    showError(err.message);
  }
}

async function toggleRule(rule) {
  try {
    await api("/api/rules/" + rule.id, {
      method: "PATCH",
      body: JSON.stringify({ enabled: !rule.enabled }),
    });
    await loadRules();
  } catch (err) {
    alert(err.message);
  }
}

async function removeRule(rule) {
  if (!confirm("确定删除规则 #" + rule.id + " " + rule.name + " ?")) {
    return;
  }
  try {
    await api("/api/rules/" + rule.id, { method: "DELETE" });
    await Promise.all([loadRules(), loadHealth()]);
  } catch (err) {
    alert(err.message);
  }
}

$("btn-new").addEventListener("click", () => openEditor(null));
$("btn-refresh").addEventListener("click", () => {
  loadRules().catch((err) => alert(err.message));
  loadHealth();
  loadLogs().catch((err) => alert(err.message));
});
$("btn-log-refresh").addEventListener("click", () => {
  loadLogs().catch((err) => alert(err.message));
});
$("btn-log-prev").addEventListener("click", () => {
  state.logOffset = Math.max(0, state.logOffset - state.logLimit);
  loadLogs().catch((err) => alert(err.message));
});
$("btn-log-next").addEventListener("click", () => {
  state.logOffset += state.logLimit;
  loadLogs().catch((err) => alert(err.message));
});
$("btn-log-clear").addEventListener("click", clearLogs);
$("btn-cancel").addEventListener("click", closeEditor);
$("rule-form").addEventListener("submit", saveRule);
$("editor").addEventListener("click", (event) => {
  if (event.target === $("editor")) {
    closeEditor();
  }
});

// 运行时间用本地时间差重绘, 不轮询 /api/health, 避免每秒查库
setInterval(renderHealth, 1000);
document.addEventListener("visibilitychange", () => {
  if (!document.hidden) {
    renderHealth();
  }
});

loadHealth();
loadRules().catch((err) => alert(err.message));
loadLogs().catch((err) => alert(err.message));
