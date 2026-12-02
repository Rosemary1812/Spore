// Extracted unchanged methods from Wuu; source revision is in extract.py.
// plugins/personal/src/prompt.ts
import { createHash } from "node:crypto";
function assemblePersonalPrompt(input) {
  if (!input || !["main", "worker"].includes(input.role)) throw new Error("unknown prompt role");
  const sections = [];
  const add = (key, content, isStatic = true) => {
    if (content?.trim()) sections.push({ key, content, static: isStatic });
  };
  add("base", "You are Wuu, an assistant helping the user. Follow the active product's instructions and the user's requests. Use only authorized tools, preserve source provenance, and distinguish verified outcomes from assumptions. Do not infer a project or a coding role from the host environment.");
  add("tool_surface", input.surface?.SystemFragment);
  if (Object.hasOwn(input.surface?.Tools ?? {}, "tool_search")) add("deferred_tool_catalog", input.surface.DeferredToolCatalog);
  add("environment", `# Explicit environment
${JSON.stringify({ cwd: input.cwd, date: input.date, provider: input.provider, model: input.model })}`);
  add("user_custom_prompt", input.user_prompt);
  for (const [index, instruction] of (input.instructions ?? []).entries()) {
    add(`instruction.${index}`, `# Provided instructions
${JSON.stringify({ path: instruction.Path, source: instruction.Source, name: instruction.Name })}
${instruction.Content}`);
  }
  add("memory_teaching", input.memory_teaching);
  add("memory_index", input.memory_index, false);
  if (input.skills?.length) add("skills", `# Explicitly provided skills
${JSON.stringify(input.skills)}`);
  if (input.role === "worker" && input.worker) {
    add("worker", `# Assigned worker context
Work only within this assignment and its authorization. Return results with their original provenance; this context does not grant permission for external actions.
${JSON.stringify(input.worker)}`);
  }
  for (const contribution of input.contributions ?? []) add(contribution.key, contribution.content, contribution.static);
  return {
    content: sections.map((section) => section.content).join("\n\n"),
    sections: sections.map((section) => ({ key: section.key, static: section.static, bytes: Buffer.byteLength(section.content), hash: createHash("sha256").update(section.content).digest("hex") }))
  };
}
const createHash6 = createHash;
var now2 = () => (/* @__PURE__ */ new Date()).toISOString();
var id = (...parts) => createHash6("sha256").update(parts.join("\0")).digest("hex").slice(0, 28);
function text3(value, key, required2 = false) {
  const field = value[key];
  if (field !== void 0 && typeof field !== "string") throw new Error(`${key} must be a string`);
  const result2 = field?.trim() ?? "";
  if (required2 && !result2) throw new Error(`${key} is required`);
  if (result2.length > 64e3) throw new Error(`${key} exceeds the size limit`);
  return result2;
}
class PersonalBinding {
  assertActive() {
    if (!this.available) throw new Error("Personal is unavailable outside its trusted user-space host");
    if (!this.active || this.lifetime?.aborted) throw new Error("Personal is inactive");
  }
  key(kind, recordID2) {
    return `${this.prefix}${kind}.${recordID2}`;
  }
  async read(kind, recordID2) {
    const { value: raw } = await this.host.call("host.storage.get", { scope: "user", key: this.key(kind, recordID2) });
    return { value: raw === null ? void 0 : JSON.parse(raw), raw };
  }
  async list(kind) {
    const { keys } = await this.host.call("host.storage.keys", { scope: "user" });
    const prefix = this.key(kind, ""), values = [];
    for (const key of keys.filter((k) => k.startsWith(prefix))) {
      const { value } = await this.host.call("host.storage.get", { scope: "user", key });
      if (value !== null) values.push(JSON.parse(value));
    }
    return values;
  }
  // Admission is a read-only decision across several async host calls. A
  // concurrent CAS must invalidate that snapshot, even while its reply is held.
  beginAuthorityMutation() {
    this.authorityEpoch++;
    this.authorityMutations++;
    return () => {
      this.authorityMutations--;
      this.authorityEpoch++;
    };
  }
  async change(kind, recordID2, mutate, expectedRevision2) {
    for (let attempt = 0; attempt < 24; attempt++) {
      const previous = await this.read(kind, recordID2);
      if (expectedRevision2 !== void 0 && (previous.value?.revision ?? 0) !== expectedRevision2) throw new Error(`revision_conflict: current revision ${previous.value?.revision ?? 0}`);
      const next = mutate(previous.value);
      if (next === previous.value) return next;
      next.revision = (previous.value?.revision ?? 0) + 1;
      next.created_at = previous.value?.created_at ?? next.created_at ?? now2();
      next.updated_at = now2();
      const finishMutation = this.beginAuthorityMutation();
      try {
        const saved = await this.host.call("host.storage.compare_exchange", { scope: "user", key: this.key(kind, recordID2), expected: previous.raw, value: JSON.stringify(next) });
        if (saved.swapped) return next;
      } finally {
        finishMutation();
      }
      if (expectedRevision2 !== void 0) throw new Error("revision_conflict: another request changed this record");
    }
    throw new Error("revision_conflict: record is busy; reload and retry");
  }
  mainID() {
    return `agent-${id(this.space, "main")}`;
  }
  async bindAgent(agent) {
    this.assertActive();
    if (agent.main_session_id) {
      await this.inspectAgent(agent);
      return agent;
    }
    const session = await this.host.call("host.session.create", {
      request_id: agent.create_request_id,
      name: agent.name,
      visibility: "plugin",
      context_source: "fresh",
      user_space_id: this.space,
      product_domain: "personal",
      agent_id: agent.agent_id
    });
    this.assertActive();
    return this.change("agent", agent.agent_id, (current) => {
      if (!current) throw new Error("agent identity disappeared during creation");
      if (current.main_session_id) {
        if (current.main_session_id !== session.session_id) throw new Error("main_session_binding_conflict");
        return current;
      }
      return { ...current, main_session_id: session.session_id, status: "active" };
    });
  }
  async inspectAgent(agent) {
    if (!agent.main_session_id) throw new Error("main_session_recovery_required: creation is incomplete");
    try {
      const inspected = await this.host.call("host.session.inspect", { session_id: agent.main_session_id });
      if (!inspected.session) throw new Error("missing session");
      return inspected;
    } catch (error) {
      throw new Error(`main_session_recovery_required: bound history unavailable; ${error instanceof Error ? error.message : String(error)}`);
    }
  }
  async ensureDefault(input) {
    const agentID = this.mainID();
    const agent = await this.change("agent", agentID, (current) => current ?? {
      agent_id: agentID,
      user_space_id: this.space,
      name: text3(input, "name") || "twin",
      kind: "main",
      responsibility: "",
      communication: "",
      main_session_id: "",
      status: "creating",
      create_request_id: `personal-main-${id(this.space)}`,
      revision: 0,
      created_at: now2(),
      updated_at: now2()
    });
    return { agent: await this.bindAgent(agent) };
  }
}
