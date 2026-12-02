import { expect, open, test } from "nsh/test";

test("agents keep their own composer and selected identity", async () => {
  const app = await open("./App.tsx", { platform: "macos", width: 1000, height: 780, reducedMotion: true });
  await app.waitFor("id:agent-小满");
  await app.waitFor("id:agent-阿青");
  await app.clear("id:composer");
  await app.type("id:composer", "小满的待发消息");
  await app.press("id:agent-阿青");
  await app.waitFor("给阿青发消息");
  await app.clear("id:composer");
  await app.type("id:composer", "阿青的待发消息");
  await app.press("id:agent-小满");
  await app.waitFor("给小满发消息");
  expect(app.value("id:composer")).toBe("小满的待发消息");
  await app.press("id:agent-阿青");
  await app.waitFor("给阿青发消息");
  expect(app.value("id:composer")).toBe("阿青的待发消息");
});


test("open the delegated task from its conversation", async () => {
  const app = await open("./App.tsx", { platform: "macos", width: 1000, height: 780, reducedMotion: true });
  await app.waitFor("查看事项");
  await app.press("查看事项");
  await app.waitFor("id:task-panel");
  expect(app.shows("整理项目进展 7")).toBe(true);
  await app.press("id:task-panel >> 阿青");
  await app.waitFor("给阿青发消息");
  expect(app.shows("id:task-panel")).toBe(false);
});
