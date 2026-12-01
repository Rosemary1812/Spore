# Validation, 2026-11-29

Branch: `codex/personal-preview`. Local app: `build/Personal.app`. No commits, remote repository, or PR were created.

## Automated checks

- NSH check passed for the Rust module and TypeScript frontend.
- Six Rust tests passed: durable input deduplication; coordinator token cannot approve or edit settings; canonical-directory write exclusion; ambiguous execution is not replayed; running work cannot be marked complete; quote identity uses persisted source content.
- `acceptance-result.json`: real Pi and Codex calls, actual calculator fixture modification and test run, automatic delivery and coordinator review, native Codex continuation, quote identity, deduplication, daemon restart, Pi session restoration, and persisted memory.
- `controls-result.json`: real Codex turn interruption, concurrent directory exclusion, native command approval forwarding and rejection, and rejection of a stale approval response. The approved-once action is implemented but was not exercised against a real escalated command.
- Packaged daemon Mach-O UUID and executable-code hash match the local build; bundle signature verification passed. Signing changes the whole-file hash.

## Native UI checks

The `.app` was opened using the native computer interface. Checked the main conversation, centered identity, avatar task panel, task details and original trace, settings fields, quote dialog, independent main/quote drafts, draft restoration, and file picker. A selected README was copied byte-for-byte into the attachment store, and its path appeared in the draft. Temporary test drafts were cleared.

A Chinese message was pasted into the native composer, sent through the UI, and received a real assistant reply. The automation tool's simulated Unicode key typing emitted only ASCII; paste worked. Chinese IME candidate composition has not been manually verified. The app was quit through its own menu and reopened with messages and the unsent draft restored.

The first native screenshot showed the full 1000×780 point light-mode window with its centered identity and bottom composer. Later background-window captures showed macOS Stage Manager thumbnails, so they were not used as evidence of detailed layout. The later polish pass below adds native long-history checks and automated light/dark and narrow-layout coverage. Native dark-mode appearance, actual IME candidate selection, large-font mode, and close-window-during-active-turn behavior remain unverified.

## UI polish pass, 2026-11-29

Reference: Wuu Personal at `a8515b245bb60828a667594d6fdc0298c8fc5c91`, especially `plugins/personal/ui/desktop.js` and the shared bubble/composer styles. Wuu was inspected read-only.

Changes: 56-point centered character and name pill; 640/768-point conversation column; blue user bubbles and neutral assistant bubbles; compact multiline composer; a 300-point, content-height profile panel with recent activities and outputs; separate name editing; disclosure controls for connection settings and raw execution logs. That pass used an approximate static SVG; it was subsequently replaced in the avatar pass below.

Quoted replies now have a bottom sheet, persisted independent draft and thread history. Assistant responses retain the originating quote ID in the daemon. Sending a quoted reply does not scroll the main list. Async send only clears the submitted draft if its contents are unchanged, and a file picker saves into the draft that opened it even if another reply is selected meanwhile. Connection errors clear after a successful poll.

Reproduced and fixed: Escape in a focused reply input could leave the modal open; closing a modal could lose the main input focus; reply send explicitly scrolled the main history; the new absolute-positioned sheet initially aligned left instead of with the conversation. Final native verification is recorded below. A later cold-launch check also found that a shell launcher replacing itself with the development host could leave macOS without a recognized application window; packaging now uses NSH’s actual application runner and the native bridge starts the daemon.

Automated: `scripts/personal check`; six Rust tests; two NSH UI regression tests at 1000×780 light and 480×780 dark, using the real native module and an isolated real daemon. These cover separate drafts, reopen restoration, Shift+Enter, composition updates without committing text, Escape in reply/settings/memory, profile navigation, all activities, and collapsed/expanded execution logs. These are headless checks, not dark-mode screenshot evidence. `tests/quote.py` received a real Pi answer and asserted its quote relationship.

Native manual operation used `.local/Personal UI Test.app` with a separate `.local/ui-polish-*` store, 36 seeded messages and seven clearly marked fixture tasks. The fixtures are layout data, not claimed agent executions. Verified full-size light screenshots, profile layout, task results including a Markdown table, outside-click dismissal, automatic reply input focus, Escape returning focus to the main composer, and real quoted send/response. Scrolled into history (native scroll fraction `0.6272018551826477`), sent a quote and received `SCROLL_OK`; after completion and closing the sheet, the scroll fraction was unchanged and the main draft remained intact.

Early CUA background-window clicks/paste targeted the underlying input; explicit accessibility value entry worked. In the final native application runner, clicking the reply input, typing ASCII and pasting Chinese were verified to target the reply input correctly. Escape returned focus to the empty main composer. A full-size screenshot confirmed that the bottom sheet is now centered. The system IME’s candidate-selection UI still needs a human check.

The native application runner was launched after both client and daemon had exited: its window appeared and the daemon returned idle without error, retaining six messages and one task. The main composer and this pass’s temporary reply draft were left empty. The app is ad hoc signed and its signature was verified.

## Boundaries

This is an experiential preview. Pixel-level Wuu parity, avatar customization, active recovery of ambiguous runs, every Codex server request type, direct image understanding by Pi, reminders, voice, Claude, and production distribution remain outside this build. Unsupported engine requests fail without granting access. A completed task means the coordinator accepted the worker report; it does not assert independent verification.

The existing Wuu and ContactSheet worktrees were inspected again; their pre-existing edits were preserved. No old Wuu data was read into the new app. Model connection uses the existing Codex ChatGPT login, as selected by the user; no secret was committed or copied into the app bundle.

The final package was reopened successfully after a client-only quit; it reused the existing daemon (PID 95889 during verification) and restored the conversation. The isolated UI fixture daemon was stopped.


## Avatar fidelity pass, 2026-11-29

The earlier approximate drawing was rejected and replaced with Wuu’s default Personal identity (`mascot-v1:round:headset:222`). Eleven vendored blobatar source files match Wuu commit `a8515b245bb60828a667594d6fdc0298c8fc5c91` byte-for-byte; both MIT notices are preserved. The native Canvas draws the original body path, projected capsule eyes, palette and single-ear headset. It has no invented mouth, gradient or full headband.

Nine expression fixtures in `app/avatar-reference.json` were generated independently from the original Wuu expression/spec modules and `_layout`, rather than from the native adapter. All nine body/eye paths and colors match. State mapping covers idle, thinking, streamed reply, sending, queued input, pending approval, error, interruption and active worker tasks. Fast expression retargeting retains the in-flight eye pose. Personal’s `disableMorph` behavior is retained.

Body breathing, bobbing/nodding, hover/focus lift, state transforms and accessory movement use NSH native animated values. Phase-shifted body curves are sampled once into native keyframes. A shared 30 fps clock updates eye projection only when its inputs change. It stops when no visible, non-minimized, non-reduced-motion avatars remain. This is a native rendering adaptation, not a claim of pixel-identical browser rasterization or support for every Wuu identity customization.

Checks: `scripts/personal check`; five avatar tests including all nine poses, retargeting, semantic states and normal/reduced-motion preview interaction; two main UI tests in light/regular and dark/narrow layouts; bundle signature verification. The main UI tests now request reduced motion to avoid waiting for infinite animation quiescence; the dedicated avatar test still exercises normal animation. The first all-JavaScript redraw implementation caused the main UI tests to time out and was replaced with the native body-animation path.

Native operation checked thinking/reply/error expressions in the preview, pause/resume, avatar-to-profile navigation, panel dismissal and client restart. The native canvas initially clipped the ear at its right edge; extending the paint area fixed it and a full-window screenshot confirmed the complete ear. Full-size screenshots were available for the preview and the main profile panel; later final-package captures showed Stage Manager thumbnails, while accessibility navigation verified the final client’s profile and main view. The default conversation was preserved, no additional model request was sent during this avatar pass, and the isolated UI fixture daemon was stopped. The final app remains open at `build/Personal.app` on `codex/personal-preview`.
