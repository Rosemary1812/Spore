// plugins/personal/src/controller-review.ts
function controllerReviewDecision(input, binding) {
  if (input.task_id !== binding.task_id || input.requirements_revision !== binding.requirements_revision || input.worker_request_id !== binding.worker_request_id) throw new Error("Controller review target or revision is no longer current");
  const bounded = (value, limit) => typeof value === "string" && value.trim().length > 0 && value.length <= limit;
  if (!["accept", "follow_up", "ask_user"].includes(String(input.decision)) || !bounded(input.summary, 8e3) || !Array.isArray(input.evidence) || input.evidence.length < 1 || input.evidence.length > 20 || input.evidence.some((value) => !bounded(value, 4e3))) throw new Error("Controller review requires a bounded decision, summary and evidence");
  if (input.decision === "follow_up" && !bounded(input.follow_up, 16e3)) throw new Error("Controller follow-up requires bounded instructions within the original task");
  if (input.decision === "ask_user" && !bounded(input.question, 4e3)) throw new Error("Controller question requires bounded text");
  return { decision: input.decision, summary: input.summary, evidence: input.evidence, ...input.decision === "follow_up" ? { follow_up: input.follow_up } : {}, ...input.decision === "ask_user" ? { question: input.question } : {} };
}

export { controllerReviewDecision };
