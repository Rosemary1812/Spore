import { expect, open, test } from "nsh/test";
import { avatarState, type AvatarSnapshot, type AvatarState } from "./avatar-state";
import { avatarLayout, colors, createAvatarMotion, eyePaths, expressions, perspectives } from "./avatar-art";
import reference from "./avatar-reference.json";

// Fixtures rendered independently from Wuu a8515b2's original component/spec and blobatar.
test("all nine poses match the original Wuu renderer", () => {
  for (const state of Object.keys(reference) as AvatarState[]) {
    const expected = reference[state];
    expect(avatarLayout.body.path).toBe(expected.body);
    expect(colors.head).toBe(expected.head);
    expect(colors.eye).toBe(expected.eye);
    const view = perspectives[state];
    expect(eyePaths(expressions[state], view.yaw, view.pitch)).toEqual(expected.eyes);
  }
});

test("interrupted transitions continue from the visible expression, then settle", () => {
  const frame = createAvatarMotion("idle");
  frame("thinking", 100, true, false);
  const before = frame("thinking", 250, true, false);
  const after = frame("responding", 250, true, false);
  expect(after.eyes).toEqual(before.eyes);
  expect(after.yaw).toBe(before.yaw);
  const settled = frame("responding", 1000, true, false);
  expect(settled.esy).toBe(expressions.responding.esy);
  const still = frame("failed", 1001, false, true);
  expect(still.eyes).toEqual(reference.failed.eyes);
  expect(still.hover).toBe(0);
  expect(still.breathe).toBe(0);
});

const idle: AvatarSnapshot = { mainStatus: "idle", error: "", messages: [], tasks: [], approvals: [] };
const message = (status: string, text = "", role = "assistant") => ({ id: "message", relatedAgentId: "", relatedTaskId: "", role, status, text, replyTo: "", at: "" });

test("avatar follows live work, not historical text or completed tasks", () => {
  expect(avatarState(idle)).toBe("idle");
  expect(avatarState({ ...idle, mainStatus: "running", messages: [message("sent", "older reply"), message("streaming")] })).toBe("thinking");
  expect(avatarState({ ...idle, mainStatus: "running", messages: [message("streaming", "new reply")] })).toBe("responding");
  expect(avatarState({ ...idle, messages: [message("queued", "next", "user")] })).toBe("queued");
  expect(avatarState(idle, true)).toBe("sending");
  expect(avatarState(idle, false, true)).toBe("failed");
  expect(avatarState({ ...idle, mainStatus: "stopping" })).toBe("interrupted");
  expect(avatarState({ ...idle, messages: [message("interrupted")] })).toBe("interrupted");
  expect(avatarState({ ...idle, messages: [message("failed"), message("sent", "recovered")] })).toBe("idle");
  expect(avatarState({ ...idle, mainStatus: "running", approvals: [{ id: "request", taskId: "task", method: "approval", detail: "", status: "pending" }] })).toBe("waiting");
  const task = { requesterId: "", assigneeId: "", parentId: "", id: "task", title: "", goal: "", cwd: "", status: "running", session: "", turn: "", revision: 1, result: "", trace: "", review: "", error: "" };
  expect(avatarState({ ...idle, tasks: [task] })).toBe("working");
  expect(avatarState({ ...idle, tasks: [{ ...task, status: "completed" }] })).toBe("idle");
});

for (const reducedMotion of [false, true]) {
  test(`avatar state changes and reduced motion=${reducedMotion}`, async () => {
    const app = await open("./AvatarPreview.tsx", { platform: "macos", width: 800, height: 600, reducedMotion });
    const states: AvatarState[] = ["thinking", "responding", "waiting", "failed", "interrupted", "working", "queued", "sending", "idle"];
    for (const state of states) {
      await app.press(`id:select-${state}`);
      await app.waitFor(`id:preview-avatar-${state}-${reducedMotion ? "still" : "animated"}`);
    }
    await app.press("id:toggle-motion");
    await app.waitFor("id:preview-avatar-idle-still");
    await app.press("id:toggle-motion");
    await app.waitFor(`id:preview-avatar-idle-${reducedMotion ? "still" : "animated"}`);
  });
}
