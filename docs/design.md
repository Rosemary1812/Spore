# Personal preview architecture

The app keeps Wuu Personal's single conversation, centered identity, avatar task panel, bottom composer, and quote reply dialog. The design reference is Wuu `a8515b245`; the installed Wuu client was also inspected read-only. The avatar reuses Wuu’s default Personal identity and vendored blobatar geometry, with its motion and accessory drawing adapted to native NSH Canvas. This preview does not import Wuu’s React, Electron, Go runtime, data, or engine code.

NSH is pinned to `4a114852947a3ed486ad90b9d2dd22a0487a15f7`, the locally available native toolchain version. Generated bindings and the native host use the same source checkout.

## Ownership

- `app/App.tsx` owns presentation, input focus, panels and drafts.
- `app/native` exports typed functions to NSH. Rust generates the TypeScript declarations.
- `personal-daemon` owns the persistent conversation, pending inputs, tasks, approval requests, and memory. SQLite uses WAL and synchronous FULL. Accepted input is persisted before it reaches an engine.
- `runtime.rs` implements Pi JSONL and Codex app-server JSON-RPC directly. Each execution is identified by an engine session and turn; PIDs are not session identities.
- `extensions/coordinator.mjs` gives only the Pi coordinator dispatch/read/continue/stop/review/memory tools. It does not implement another model loop.

The loopback server uses a random capability token written in the owner's private data directory. The Pi extension receives a different token limited to coordinator tools. Neither token is sent to an LLM. HTTP is local only. The UI requests typed snapshots with a revision counter; streamed content is batched every 250–350 ms. This is a preview snapshot protocol, not an event-log replay protocol.

A completed Codex turn enters review. Its result enters Pi's durable inbox after Pi's current turn settles. Pi explicitly records its review before accepting the task. This is review of the executor's report; it does not imply independent verification. Additional requirements increment the task revision and resume the same native Codex thread. Only one active writer per canonical project directory is allowed.

An interrupted daemon leaves unfinished tasks as unknown and pending approvals expired. It does not replay ambiguous work. The preview shows the trace for manual reconciliation; automated native-session reconciliation is deferred. Main inputs waiting in the inbox can resume; a recorded send with unknown acceptance is never automatically retried.

## Engine access

Pi 1.5.2 and Codex CLI 0.170.0 are the observed local versions. Pi has no built-in filesystem, shell, discovered extensions, skills or MCP tools in the coordinator profile. Codex starts with workspace-write and on-request approvals, routed to the user. Command/file-change approval requests expose accept-once and decline; unsupported request types return a protocol error without granting permission.

The user chose to reuse the existing ChatGPT login. Personal's private Pi profile resolves the current Codex access token through a local helper. It does not copy the token or refresh token into the repository or modify Codex authentication. Codex owns refresh. If its token expires, open Codex and reconnect Personal. Other providers continue to use the regular Pi configuration.

## Preview limits

The initial release targets macOS. Claude, reminders, automation, cloud sync, browser control, voice, and direct image understanding by the coordinator are not yet implemented. Full pixel equivalence, avatar customization, and complete dark/narrow-window coverage are not implied by preserving the layout. The task trace is capped in the UI snapshot; the engine's native session remains the authoritative complete record.

Closing the window hides it and keeps work running. The tray can reopen it. Quitting the client also keeps the daemon running, stated in the tray menu. `rpc shutdown` requests all current turns to stop; `rpc daemon_exit` then closes an idle daemon. A local ad hoc signed `build/Personal.app` bundles the native development host, static UI bundle, daemon, extension and Codex credential resolver. It was launched and exercised directly. A production installer, automatic startup, notarized distribution, and cross-platform packaging are deferred.

Attachments are copied locally and handed to the execution assistant through their saved paths. The coordinator does not itself inspect images.
