// Embedded after the extracted Personal methods by the native runner.
import { readFileSync, writeFileSync, renameSync } from "node:fs";
import { join } from "node:path";
let input = "";
for await (const chunk of process.stdin) input += chunk;
const request = JSON.parse(input);
const binding = new PersonalBinding();
const dir = process.env.PERSONAL_AGENT_DIR;
const sessionId = process.env.PERSONAL_AGENT_SESSION;
const storage = join(dir, "personal-binding-" + sessionId + ".json");
let records;
try {
  records = JSON.parse(readFileSync(storage, "utf8"));
} catch (error) {
  if (error.code !== "ENOENT") throw error;
  records = {};
}
binding.space = process.env.PERSONAL_AGENT_ID;
binding.prefix = `personal.v1.${id(binding.space)}.`;
binding.active = binding.available = true;
binding.authorityEpoch = binding.authorityMutations = 0;
binding.host = { async call(method, params) {
  if (method === "host.session.create") return {session_id: sessionId};
  if (method === "host.session.inspect") return {session: params.session_id === sessionId ? {session_id: sessionId} : null};
  if (method === "host.storage.get") return {value: records[params.key] ?? null};
  if (method === "host.storage.compare_exchange") {
    const current = records[params.key] ?? null;
    if (current !== params.expected) return {swapped:false, value:current};
    records[params.key] = params.value;
    const tmp = storage + "." + process.pid;
    writeFileSync(tmp, JSON.stringify(records), { mode: 0o600 });
    renameSync(tmp, storage);
    return {swapped:true, value:params.value};
  }
  throw new Error("Unsupported Personal host service " + method);
} };
const {agent} = await binding.ensureDefault({name: request.name});
if (agent.main_session_id !== sessionId) throw new Error("Personal session binding changed");
if (agent.name !== request.name || agent.responsibility !== request.duty) {
  await binding.change("agent", agent.agent_id, previous => ({
    ...previous, name:request.name, responsibility:request.duty
  }), agent.revision);
}
const prompt = assemblePersonalPrompt({
  role: "main", provider: "openai-codex", model: request.model,
  cwd: process.cwd(), date: new Date().toISOString().slice(0, 10),
  user_prompt: `你是 ${request.name}，职责：${request.duty}。用简洁中文回答。用户明确要求创建 Agent、委派事项或记住偏好时，实际调用对应工具。创建和分派是两个不同动作。事项完成后会回传，先结束当前回合，不轮询。收到执行者报告后检查目标，再用 task_review 接受或追加要求。权限由用户决定。`,
  memory_index: request.context ? JSON.stringify(request.context) : undefined
});
process.stdout.write(prompt.content);
