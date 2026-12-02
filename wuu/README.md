# Wuu Personal embedded runtime

This directory contains the native Wuu model/tool loop and the original Personal identity, prompt, explicit-memory and result-review code used in the standalone client. Source revision: blueberrycongee/wuu `1bb7c71c4a24c40820fea0d78667941f269e68af`, licensed under the included MIT LICENSE. The Wuu working copy and its installed app are not runtime dependencies.

## Source boundaries

| Extracted entry | What the workspace actually uses |
| --- | --- |
| `internal/agent`, `internal/providers/codex` and their 34 in-module package dependencies | The original Wuu StreamRunner and DefaultDriver select model steps and execute tools. The original Codex subscription provider performs the model transport with the user's existing local login. No Codex CLI runs Wuu turns. |
| `plugins/personal/src/index.ts` | Original ensureDefault, binding/inspection, CAS and revision methods bind the native session. Each workspace Agent ID has its own Personal identity scope. A change of kernel creates a fresh native session under that same workspace Agent. |
| `plugins/personal/src/prompt.ts` | The original assemblePersonalPrompt composes the model's system message with identity, current workspace context and memory. |
| `plugins/personal/src/controller-review.ts` | The original review validator checks the exact task, worker request and requirements revision and requires evidence. The Rust daemon checks the caller and supplies the persisted binding. |
| `plugins/personal/src/personal-records.ts` | The original PersonalRecords.create validates a host-bound actor and message source, creates revisions and records source/contribution history. The workspace daemon holds its state lock, selects an actual user message in this Agent's own history, and commits the returned record. JSON helpers hold no secondary persistent memory store. |

The Python extraction script uses `go list -deps` to derive the Go import closure, reads tracked files from the pinned Git object, and extracts the compiled upstream JavaScript methods. It runs against a developer checkout only when updating the source snapshot. Use a clean checkout of the specified revision for that operation. Generated Go sources live under `internal/`; the Personal extracts are `cmd/personal-wuu/personal.inc.mjs`, `personal-records.mjs` and `controller-review.mjs`. This snapshot includes 253 files in the Go dependency closure and occupies 2.5 MiB of filesystem blocks. The tested Darwin arm64 executable was 18,840,722 bytes.

The workspace daemon owns agents, task routing, status, worker grants and the shared UI state. Native Wuu history is a private per-session JSON transcript under the Agent directory. The extracted Personal binding is stored alongside that transcript. The original Wuu project host, Electron client, Coding desktop package, calendar and GenUI are outside this build. The workspace currently exposes explicit preference save/list/delete, rather than every operation in the upstream memory plugin.

## Running the native engine

From the repository root run `./wuu/build.sh` with Go 1.27 and Node installed. It writes the executable and the workspace tool schema to `wuu/bin/`. The daemon passes the scoped endpoint, token, Agent ID, session and private data path. The native process supports JSONL get_state/prompt/abort, streams text and tool activity, and sends a settled event after persisting the terminal response. `PERSONAL_WUU_MODEL` selects the model (default gpt-6.1-terra); `PERSONAL_NODE` selects the Node binary. The provider reads the user's Codex login through the native read-only external credential adapter. It cannot refresh an expired external login itself.

## Verification

- `python3 wuu/tests/real-turn.py` runs the actual Wuu provider and tool loop in a temporary directory with a local, token-checked fixture tool service. The model calls agent_list and returns a name supplied solely by that service. A second native process answers a question about that name from its saved transcript. The test checks the original identity binding is unchanged and that the second answer did not reread the tool service. This test consumes normal model usage.
- `node --test wuu/tests/records-review.mjs` checks the original memory and review operations using isolated request/response processes. It checks source timestamps and references, actor isolation, replay, and rejection of stale worker/revision, invented source, and missing review evidence.

On 2026-12-02, both checks passed locally with the standalone build. Workspace UI, task delivery, handoff and external engine integrations are tested separately by the host application.
