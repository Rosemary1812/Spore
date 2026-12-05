import { expect, open, test } from "nsh/test";

for (const appearance of ["light", "dark"] satisfies ("light" | "dark")[]) {
  test(`${appearance}: quote drafts, dismissal, profile and settings`, async () => {
    const app = await open("./App.tsx", { platform: "macos", width: appearance === "light" ? 1000 : 480, height: 780, colorScheme: appearance, reducedMotion: true });
    await app.waitFor("id:reply-assistant-17");
    await app.clear("id:composer");
    await app.type("id:composer", "主聊天草稿");
    await app.press("id:reply-assistant-17");
    await app.waitFor("引用回复");
    await app.clear("id:reply-input");
    await app.type("id:reply-input", "独立引用草稿");
    await app.compose("id:reply-input", "中文候选");
    expect(app.value("id:reply-input")).toBe("独立引用草稿");
    await app.compose("id:reply-input", "");
    await app.keyboard.press("shift+enter");
    expect(app.value("id:reply-input")).toBe("独立引用草稿\n");
    expect(app.value("id:composer")).toBe("主聊天草稿");
    await app.keyboard.press("escape");
    await app.waitUntil(() => !app.shows("id:reply-panel"));
    await app.press("id:reply-assistant-17");
    expect(app.value("id:reply-input")).toBe("独立引用草稿\n");
    await app.press("关闭引用回复");
    await app.press("id:avatar");
    await app.waitFor("id:task-panel");
    expect(app.shows("最近活动")).toBe(true);
    await app.press("查看全部");
    expect(app.shows("整理项目进展 1")).toBe(true);
    await app.press("整理项目进展 1");
    expect(app.shows("UI_FIXTURE_TRACE: this is fixture output, not an engine execution.")).toBe(false);
    await app.press("查看执行记录 ›");
    expect(app.shows("UI_FIXTURE_TRACE: this is fixture output, not an engine execution.")).toBe(true);
    await app.keyboard.press("escape");
    await app.waitUntil(() => !app.shows("id:task-panel"));
    await app.press("id:avatar");
    await app.waitFor("id:settings-panel");
    expect(app.shows("Pi 程序路径")).toBe(false);
    await app.press("模型与连接设置 ›");
    await app.press("pi");
    expect(app.shows("Pi 程序路径")).toBe(true);
    await app.keyboard.press("escape");
    await app.waitUntil(() => !app.shows("id:settings-panel"));
    await app.press("id:avatar");
    await app.press("记住的事");
    await app.keyboard.press("escape");
    await app.waitUntil(() => !app.shows("id:memory-panel"));
    expect(app.value("id:composer")).toBe("主聊天草稿");
  });
}
