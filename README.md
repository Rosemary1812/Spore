# Personal

A native macOS preview of a persistent personal assistant that delegates work to Codex. The client uses NSH; its orchestration and engine adapters are new Rust code.

本机可直接双击 `build/Personal.app`。App 包含原生客户端、调度后台和 Pi 工具扩展，运行时使用已安装的 Pi、Codex 和 Python 3。

源码开发：

```sh
./scripts/personal run
```

The first native build takes several minutes. Subsequent UI edits hot reload. Click the centered avatar to see tasks, click the name to edit the assistant, and use **头像 → 助手设置** to select the project folder. Tell the assistant what to do; Codex works in that folder and reports back. Requests for additional permissions appear in the conversation. Quoted replies open in a centered bottom sheet with their own history and draft. Escape or a click outside dismisses it; the main conversation keeps its reading position. Replies and unsent drafts survive reopening the window. Model paths and raw task logs are available behind disclosure controls.

The preview has been configured locally to use Pi's `openai-codex` provider and the existing Codex ChatGPT login, per the user's choice. No credentials are tracked. On a new setup:

```sh
python3 scripts/use-codex-login.py
# Then choose openai-codex / gpt-6.1-terra in the app's model settings.
```

The helper reads the current Codex access token only when Pi needs it. Open Codex to refresh its login if Personal reports an expired token, then reconnect. You can also select another provider already configured in Pi.

## Local toolchain

This workspace currently reuses the installed Rust toolchain and NSH CLI from `/Users/lulingxi/Coding/ContactSheet`. The native app's NSH source is a separate local checkout at `toolchain/nsh`, pinned to `4a114852947a3ed486ad90b9d2dd22a0487a15f7`. Neither Wuu nor Still's app code is a runtime dependency.

To use another machine, install Rust and Pi/Codex, clone `https://github.com/longbridge/nsh` to `toolchain/nsh`, check out the pinned commit, and set `NSH_BIN` to its built CLI. The launcher also accepts `PERSONAL_CARGO_HOME`, `PERSONAL_RUSTUP_HOME`, `PERSONAL_HOME`, `PERSONAL_PI`, and `PERSONAL_CODEX`. Configure absolute CLI paths in the app if they are not on PATH. `scripts/bundle-preview` builds NSH’s native application runner and creates a local ad hoc signed `.app` with the daemon and extension. The app starts its bundled daemon directly; no shell launcher or development server is needed. It is a macOS preview, not a notarized distribution installer.

## Data and lifecycle

Data: `~/Library/Application Support/PersonalNSH`. The folder contains SQLite state, Pi sessions, engine diagnostics, private connection capabilities, and drafts. It is independent of Wuu. Do not commit this folder or share raw session logs containing private prompts.

Closing the window keeps work running; use the tray to reopen it. To stop work and then exit the backend:

```sh
./scripts/personal rpc shutdown
# Wait until the current turns have stopped.
./scripts/personal rpc daemon_exit
```

## Checks

```sh
./scripts/personal check
./scripts/personal test
python3 tests/acceptance.py
python3 tests/controls.py
```

The acceptance script uses real Pi and Codex calls, a separate `.local/acceptance-*` state directory, and a two-file calculator fixture. It incurs normal model usage. It checks dispatch, an actual code fix and test run, result review, session resume, quote identity, deduplication, and restart persistence. Its result is recorded in `docs/acceptance-result.json` when successful.

UI regression checks use an isolated fixture (never the default data directory):

```sh
python3 tests/ui_fixture.py
PERSONAL_HOME="$(cat .local/ui-fixture-path)" ./scripts/personal ui-test
python3 tests/quote.py
PERSONAL_HOME="$(cat .local/ui-fixture-path)" ./scripts/personal rpc daemon_exit
```

The two UI tests cover light/regular and dark/narrow layouts, independent quote drafts, Shift+Enter, composition updates, Escape dismissal, tasks, memory, and settings. The quote check uses a real model call.

See [design and limits](docs/design.md). Direct image understanding by the coordinator, voice, reminders, Claude, and a standalone signed installer are not included yet.

Attachments are copied locally and handed to the execution assistant through their saved paths. The coordinator does not itself inspect images.

Avatar checks: `scripts/personal avatar-test` compares all nine expressions against fixtures generated directly from Wuu, checks interrupted transitions and state mapping, and exercises normal/reduced-motion previews. `scripts/preview-avatar` builds an isolated native preview at `.local/Avatar Preview.app`. The default avatar follows Wuu’s round, single-ear headset identity; body motion runs natively and eye contours use the original sphere projection.

Recovery regressions: `scripts/personal recovery-test` injects lost acknowledgements, daemon restarts and unresponsive Pi processes using isolated protocol fixtures. `scripts/personal recovery-ui-test` exercises the native reconnect button. Unknown tasks retain their directory reservation; reconnecting the main assistant never automatically resends an unconfirmed input. See [recovery fixes](docs/recovery-fixes-2026-11-29.md).
