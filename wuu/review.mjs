import { controllerReviewDecision } from "./controller-review.mjs";
let raw = "";
for await (const chunk of process.stdin) raw += chunk;
try {
  const { input, binding } = JSON.parse(raw);
  if (!binding?.task_id || !binding?.worker_request_id || !Number.isSafeInteger(binding?.requirements_revision)) {
    throw new Error("Incomplete task review binding");
  }
  const value = controllerReviewDecision(input, binding);
  console.log(JSON.stringify({ok: true, value}));
} catch (error) {
  console.log(JSON.stringify({ok: false, error: error.message}));
}
