import { mount, cleanup, colorScheme, signal, effect, keymap, computed, List, Overlay, Scroll, Text, View, type InputRef, type ListRef, type ViewStyle } from "nsh";
import { Button, Dialog, Input, TextView, Tooltip } from "nsh/base";
import { currentWindow, Tray } from "nsh/desktop";
import { Personal } from "personal/native";
import avatar from "./assets/avatar.svg";
import { Avatar } from "./Avatar";
import { avatarLabels, avatarState } from "./avatar-state";

type State = Awaited<ReturnType<typeof Personal.snapshot>>;
type Message = State["messages"][number];
type Task = State["tasks"][number];
type Settings = State["settings"];
type Panel = "closed" | "profile" | "settings" | "identity" | "memory";
const dark = () => colorScheme() === "dark";
const c = {
  get paper() { return dark() ? "#19191c" : "#faf9f7"; },
  get card() { return dark() ? "#242428" : "#ffffff"; },
  get text() { return dark() ? "#eeeeee" : "#262529"; },
  get muted() { return dark() ? "#a3a0aa" : "#89838b"; },
  get line() { return dark() ? "#38363d" : "#e9e6e8"; },
  get bubble() { return dark() ? "#303034" : "#eeedeb"; },
  accent: "#3566f0",
};
const row: ViewStyle = { flexDirection: "row", alignItems: "center", gap: 8 };
const statuses: Record<string, string> = { waiting: "等待协作结果", idle: "随时在这里", connecting: "正在连接", running: "正在处理", starting: "准备执行", approval: "需要你确认", stopping: "正在停止", review: "等待检查", completed: "已完成", failed: "执行失败", error: "连接有问题", cancelled: "已停止", unknown: "需要核查", queued: "等待发送", sent: "已发送", sending: "正在发送", interrupted: "已中断" };
const status = (value: string) => statuses[value] ?? value;
const activeTask = (t: Task) => ["queued", "starting", "running", "approval", "stopping"].includes(t.status);

function Action(p: { label: string; onPress: () => void; primary?: boolean; disabled?: boolean; id?: string; icon?: string }) {
  return <Button testID={p.id} accessibilityLabel={p.label} disabled={p.disabled} onPress={p.onPress}
    tooltip={<Tooltip style={{ padding: 7, borderRadius: 7, backgroundColor: c.text }}><Text style={{ fontSize: 12, color: c.paper }}>{p.label}</Text></Tooltip>}
    hoverStyle={{ backgroundColor: p.primary ? "#2956d6" : c.bubble }} focusVisibleStyle={{ borderColor: c.accent, borderWidth: 2 }}
    style={{ paddingHorizontal: p.icon ? 0 : 12, paddingVertical: p.icon ? 0 : 7, width: p.icon ? 32 : undefined, height: p.icon ? 32 : undefined, justifyContent: "center", alignItems: "center", borderRadius: 16, backgroundColor: p.primary ? c.accent : "transparent", opacity: p.disabled ? 0.35 : 1 }}>
    <Text style={{ fontSize: p.icon === "↩" ? 15 : p.icon ? 20 : 13, color: p.primary ? "#ffffff" : c.muted }}>{p.icon ?? p.label}</Text>
  </Button>;
}
function Field(p: { label: string; value: string; onChange: (v: string) => void; placeholder?: string; focus?: boolean }) {
  return <View style={{ gap: 6 }}><Text style={{ fontSize: 12, color: c.muted }}>{p.label}</Text>
    <Input accessibilityLabel={p.label} autoFocus={p.focus} value={p.value} onChange={e => p.onChange(e.value)} placeholder={p.placeholder}
      style={{ height: 38, paddingHorizontal: 10, fontSize: 14, color: c.text, backgroundColor: c.bubble, borderRadius: 9 }} />
  </View>;
}
function SettingsPanel(p: { value: Settings; identity: boolean; save: (s: Settings) => Promise<void>; close: () => void }) {
  const name = signal(p.value.name), workspace = signal(p.value.workspace), pi = signal(p.value.piPath), codex = signal(p.value.codexPath), provider = signal(p.value.provider), model = signal(p.value.model);
  const duty = signal(p.value.duty), kernel = signal(p.value.kernel);
  const advanced = signal(false), saving = signal(false), error = signal("");
  async function save() {
    saving.set(true);
    try { await p.save({ ...p.value, name: name().trim() || p.value.name, duty: duty().trim(), kernel: kernel(), workspace: workspace(), piPath: pi(), codexPath: codex(), provider: provider(), model: model() }); p.close(); }
    catch (e) { error.set(String(e)); } finally { saving.set(false); }
  }
  return <Dialog testID="settings-panel" accessibilityLabel={p.identity ? "编辑助手" : "助手设置"} onOpenChange={e => { if (!e.open) p.close(); }} backdropStyle={{ backgroundColor: "#00000025" }}
    style={{ width: p.identity ? 360 : 480, maxWidth: "92%", maxHeight: "85%", padding: 24, gap: 18, borderRadius: 24, backgroundColor: c.card }}>
    <View style={row}><Text style={{ flex: 1, fontSize: 18, fontWeight: "600", color: c.text }}>{p.identity ? "Agent 身份" : "助手设置"}</Text><Action label="关闭设置" icon="×" onPress={p.close} /></View>
    <Scroll style={{ flexShrink: 1 }} contentStyle={{ gap: 16 }}>
      <If when={p.identity} else={<View style={{ gap: 14 }}>
        <Text style={{ fontSize: 12, color: c.muted }}>Agent 内核</Text>
        <View style={row}><Each of={["wuu", "codex", "claude", "pi"]}>{k => <Action label={k()} primary={kernel() === k()} onPress={() => kernel.set(k())} />}</Each></View>
        <Field label="工作目录" value={workspace()} onChange={workspace.set} />
        <Action label="选择文件夹…" onPress={() => { void Personal.chooseWorkspace().then(path => { if (path) workspace.set(path); }).catch(e => error.set(String(e))); }} />
        <Text style={{ fontSize: 12, lineHeight: 19, color: c.muted }}>执行助手在这个目录处理任务，需要额外权限时会请你确认。</Text>
        <Action label={advanced() ? "收起模型与连接设置" : "模型与连接设置 ›"} onPress={() => advanced.set(!advanced())} />
        <If when={advanced()}><View style={{ gap: 14 }}>
          <If when={kernel() === "pi"}><Field label="Pi 程序路径" value={pi()} onChange={pi.set} /></If><If when={kernel() === "codex"}><Field label="Codex 程序路径" value={codex()} onChange={codex.set} /></If>
          <If when={kernel() === "pi"}><Field label="模型提供方" value={provider()} onChange={provider.set} placeholder="使用 Pi 默认配置" /><Field label="模型" value={model()} onChange={model.set} placeholder="使用 Pi 默认模型" /></If>
          <Text style={{ fontSize: 12, color: c.muted }}>使用本机登录信息。更换内核后，身份和事项继续保留。</Text>
        </View></If>
      </View>}><View style={{ alignItems: "center", paddingBottom: 8 }}><Avatar size={80} state="idle" static /></View><Field label="职责" value={duty()} onChange={duty.set} /><Field label="名字" focus value={name()} onChange={name.set} /></If>
      <If when={error()}><Text style={{ fontSize: 13, color: "#b45147" }}>{error()}</Text></If>
    </Scroll>
    <Action label={saving() ? "正在保存…" : "保存"} primary disabled={saving()} onPress={() => { void save(); }} />
  </Dialog>;
}
function App() {
  const agentId = signal(""), rosterOpen = signal(false), roster = signal<State["agents"]>([]);
  const state = signal<State | null>(null), notice = signal(""), connectionError = signal(""), panel = signal<Panel>("closed"), selected = signal(""), memoryDraft = signal("");
  const draft = signal(""), reply = signal<Message | null>(null), replyDraft = signal(""), sending = signal(false), followup = signal("");
  const viewport = signal({ width: 1000, height: 780 }), showAll = signal(false), composing = signal(false), avatarFocused = signal(false);
  const avatarActivity = computed(() => avatarState(state(), sending(), Boolean(connectionError())));
  let list: ListRef | undefined, replyList: ListRef | undefined, mainInput: InputRef | undefined, replyInput: InputRef | undefined;
  let mounted = true, polling = false;
  const window = currentWindow();
  window.set({ title: "Personal", titleBar: { style: "hidden", height: 42 } });
  window.on("closePress", () => window.hide());
  window.focus();
  Tray.set({ icon: avatar, tooltip: "Personal", onClick: () => window.focus(), menu: [{ label: "打开 Personal", onSelect: () => window.focus() }, { label: "停止当前 Agent", onSelect: () => { void act(() => Personal.stop(agentId())); } }, { label: "退出客户端（后台继续）", role: "quit" }] });
  cleanup(() => { mounted = false; Tray.set(null); });
  async function refresh() {
    if (polling) return;
    polling = true;
    try { const requested = agentId();
      const next = await Personal.snapshot(requested);
      if (mounted && requested === agentId()) {
        if (next.sequence !== state()?.sequence) roster.set([...next.agents].sort((a, b) => Number(b.id === next.mainAgentId) - Number(a.id === next.mainAgentId)));
        if (next.selectedAgentId !== state()?.selectedAgentId) {
          agentId.set(next.selectedAgentId); draft.set(Personal.draft(next.selectedAgentId));
        }
        if (next.sequence !== state()?.sequence || next.selectedAgentId !== state()?.selectedAgentId) state.set(next); connectionError.set(""); } }
    catch (e) { if (mounted) connectionError.set(String(e)); } finally { polling = false; }
  }
  async function act(work: () => Promise<void>) { notice.set(""); try { await work(); await refresh(); } catch (e) { notice.set(String(e)); } }
  void Personal.start().then(refresh).catch(e => notice.set(String(e)));
  const timer = setInterval(() => { void refresh(); }, 350); cleanup(() => clearInterval(timer));
  effect(() => {
    if (composing() || (!reply() && panel() === "closed")) return;
    return keymap.bind("escape", () => {
      if (reply()) closeReply();
      else closePanel();
    }, { when: "always" });
  });
  const width = () => viewport().width >= 1024 ? 768 : 640;
  const busy = () => ["running", "stopping"].includes(state()?.mainStatus ?? "");
  const messages = () => state()?.messages.filter(m => m.text || m.status === "streaming") ?? [];
  const mainMessages = () => messages().filter(m => !m.replyTo);
  const replies = () => messages().filter(m => m.replyTo === reply()?.id);
  const tasks = () => [...(state()?.tasks ?? [])].reverse();
  const task = () => tasks().find(t => t.id === selected());
  const agentColor = (id: string | undefined) => {
    if (!id || id === state()?.mainAgentId) return undefined;
    const index = Array.from(id).reduce((n, char) => n + char.charCodeAt(0), 0) % 5;
    return ["#9fc9b8", "#ebba91", "#b4aedb", "#afcbe1", "#dbaabb"][index];
  };
  function openAgent(id: string) {
    if (sending()) return;
    rosterOpen.set(false);
    if (agentId() === id) return;
    agentId.set(id); state.set(null); draft.set(Personal.draft(id)); reply.set(null);
    panel.set("closed"); selected.set(""); notice.set(""); memoryDraft.set(""); void refresh();
  }
  function agentName(id: string | undefined) {
    return state()?.agents.find(a => a.id === id)?.name;
  }
  function closePanel() { panel.set("closed"); selected.set(""); mainInput?.focus(); }
  function closeReply() { reply.set(null); mainInput?.focus(); }
  function quote(m: Message) { const root = messages().find(item => item.id === m.replyTo) ?? m; panel.set("closed"); replyDraft.set(Personal.draft(root.id)); reply.set(root); }
  function edit(value: string, inReply = false) {
    const key = inReply ? reply()?.id : agentId();
    if (!key) return;
    if (inReply) replyDraft.set(value); else draft.set(value);
    try { Personal.saveDraft(key, value); } catch (e) { notice.set(String(e)); }
  }
  async function send(inReply = false) {
    const original = inReply ? replyDraft() : draft(), value = original.trim(), key = inReply ? reply()?.id : agentId();
    if (!key || !value || sending()) return;
    sending.set(true); notice.set("");
    try {
      await Personal.send(agentId(), Personal.newId(), value, inReply ? key : "");
      if (Personal.draft(key) === original) { Personal.saveDraft(key, ""); if (!inReply) draft.set(""); else if (reply()?.id === key) replyDraft.set(""); }
      await refresh();
      if (inReply) { replyList?.scrollToEnd({ animated: true }); replyInput?.focus(); }
      else { list?.scrollToEnd({ animated: true }); mainInput?.focus(); }
    } catch (e) { notice.set(String(e)); } finally { sending.set(false); }
  }
  async function attach(inReply: boolean) {
    const key = inReply ? reply()?.id : agentId();
    if (!key) return;
    await act(async () => {
      const files = await Personal.attachFiles();
      if (!files) return;
      const value = `${Personal.draft(key)}\n\n${files}`.trim();
      Personal.saveDraft(key, value);
      if (!inReply && key === agentId()) draft.set(value); else if (reply()?.id === key) replyDraft.set(value);
    });
  }
  function MessageRow(p: { message: () => Message; thread?: boolean }) {
    const user = () => p.message().role === "user";
    const count = () => messages().filter(m => m.replyTo === p.message().id).length;
    return <View style={{ width: "100%", maxWidth: width(), alignSelf: "center", paddingHorizontal: 20, paddingVertical: 7, alignItems: user() ? "flex-end" : "flex-start" }}>
      <View style={{ maxWidth: "88%", paddingHorizontal: 16, paddingVertical: 9, borderRadius: 22, backgroundColor: user() ? c.accent : c.bubble }}>
        <If when={p.message().text} else={<Text style={{ color: c.muted, fontSize: 15 }}>正在想…</Text>}>
          <If when={user()} else={<TextView markdown={p.message().text} options={{ streaming: p.message().status === "streaming" }} selectable styles={{ root: { color: c.text, fontSize: 16, lineHeight: 22 } }} />}>
            <View selectable><Text style={{ fontSize: 16, lineHeight: 22, color: "#ffffff" }}>{p.message().text}</Text></View>
          </If>
        </If>
      </View>
      <If when={p.message().relatedAgentId || p.message().relatedTaskId}><View style={row}>
        <If when={p.message().relatedAgentId}><Action label={agentName(p.message().relatedAgentId) ?? "打开 Agent"} onPress={() => openAgent(p.message().relatedAgentId)} /></If>
        <If when={p.message().relatedTaskId}><Action label="查看事项" onPress={() => { selected.set(p.message().relatedTaskId); followup.set(Personal.draft(`task-${selected()}`)); panel.set("profile"); }} /></If>
      </View></If>
      <View style={{ ...row, height: 22, gap: 2 }}>
        <If when={!p.thread}><Action id={`reply-${p.message().id}`} label="引用回复" icon="↩" onPress={() => quote(p.message())} /><If when={count() > 0}><Action label={`${count()} 条回复`} onPress={() => quote(p.message())} /></If></If>
        <If when={p.message().status !== "sent" && p.message().status !== "streaming"}><Text style={{ fontSize: 11, color: c.muted }}>{status(p.message().status)}</Text></If>
      </View>
    </View>;
  }
  function Composer(p: { inReply?: boolean }) {
    const height = signal(22);
    const hasDraft = () => Boolean((p.inReply ? replyDraft() : draft()).trim());
    const stopping = () => state()?.mainStatus === "stopping";
    return <View style={{ width: "100%", maxWidth: width(), alignSelf: "center", paddingHorizontal: p.inReply ? 12 : 20, paddingBottom: p.inReply ? 12 : 18, paddingTop: 8 }}>
      <View style={{ ...row, gap: 4, padding: 7, borderWidth: 1, borderColor: c.line, borderRadius: 27, backgroundColor: c.card, alignItems: "flex-end" }}>
        <Action label="添加文件" icon="＋" onPress={() => { void attach(Boolean(p.inReply)); }} />
        <Input ref={ref => { if (p.inReply) replyInput = ref; else mainInput = ref; }} autoFocus accessibilityLabel={p.inReply ? "引用回复内容" : `给${state()?.settings.name ?? ""}发消息`}
          testID={p.inReply ? "reply-input" : "composer"} value={p.inReply ? replyDraft() : draft()} onChange={e => edit(e.value, p.inReply)} placeholder={p.inReply ? "回复这条消息…" : "发消息…"}
          onCompositionChange={e => composing.set(e.composing)} multiline submitBehavior="submit" onSubmit={() => { void send(p.inReply); }} onContentSizeChange={e => height.set(Math.max(22, Math.min(132, e.size.height)))}
          style={{ flex: 1, height: height() + 10, paddingHorizontal: 4, paddingVertical: 5, fontSize: 16, lineHeight: 22, color: c.text, placeholderColor: c.muted }} />
        <If when={!busy() || hasDraft()}>
          <Action id={p.inReply ? "reply-send" : "send"} label="发送消息" icon="↑" primary disabled={sending() || !hasDraft()} onPress={() => { void send(p.inReply); }} />
        </If>
        <If when={busy()}>
          <Action id={p.inReply ? "reply-stop" : "stop"} label={stopping() ? "正在停止回复" : "停止回复"} icon="■" disabled={stopping()} onPress={() => { void act(() => Personal.stop(agentId())); }} />
        </If>
      </View>
    </View>;
  }
  function TaskDetail(p: { task: () => Task | undefined }) {
    const trace = signal(false);
    return <View style={{ gap: 14 }}>
      <Action label="‹ 最近活动" onPress={() => selected.set("")} />
      <Text style={{ fontSize: 18, fontWeight: "600", color: c.text }}>{p.task()?.title}</Text>
      <Text style={{ fontSize: 12, color: c.muted }}>{status(p.task()?.status ?? "")} · 第 {p.task()?.revision} 轮</Text>
      <View style={row}><Each of={[p.task()?.requesterId, p.task()?.assigneeId].filter((id): id is string => Boolean(id))}>{id => <Action label={agentName(id()) ?? id()} onPress={() => openAgent(id())} />}</Each></View>
      <TextView markdown={p.task()?.goal ?? ""} selectable styles={{ root: { fontSize: 14, color: c.text } }} />
      <If when={p.task()?.error}><Text style={{ fontSize: 13, color: "#b45147" }}>{p.task()?.error}</Text></If>
      <If when={p.task()?.result}><Text style={{ fontSize: 12, color: c.muted }}>执行结果</Text><TextView markdown={p.task()?.result ?? ""} selectable styles={{ root: { fontSize: 14, color: c.text } }} /></If>
      <If when={p.task()?.review}><Text style={{ fontSize: 12, color: c.muted }}>助手检查</Text><TextView markdown={p.task()?.review ?? ""} selectable styles={{ root: { fontSize: 14, color: c.text } }} /></If>
      <If when={["queued", "running", "starting", "approval", "stopping"].includes(p.task()?.status ?? "")} else={<View style={{ gap: 8 }}><Field label="继续这件事" value={followup()} onChange={v => { followup.set(v); const t = p.task(); if (t) Personal.saveDraft(`task-${t.id}`, v); }} placeholder="补充要求…" /><Action label="继续执行" disabled={!followup().trim() || !["completed", "review", "failed", "cancelled"].includes(p.task()?.status ?? "") || p.task()?.requesterId !== agentId()} onPress={() => { const t = p.task(); if (t) void act(async () => { await Personal.continueTask(agentId(), t.id, followup()); Personal.saveDraft(`task-${t.id}`, ""); followup.set(""); }); }} /></View>}>
        <Action label="停止这个事项" onPress={() => { const t = p.task(); if (t) void act(() => Personal.stopTask(agentId(), t.id)); }} />
      </If>
      <Action label={trace() ? "收起执行记录" : "查看执行记录 ›"} onPress={() => trace.set(!trace())} />
      <If when={trace()}><Text style={{ fontSize: 11, color: c.muted }}>{p.task()?.cwd}</Text><Text style={{ fontSize: 11, lineHeight: 17, color: c.muted, fontFamily: "Menlo" }}>{p.task()?.trace || "尚无记录"}</Text></If>
    </View>;
  }
  function TaskRow(p: { task: () => Task; output?: boolean }) {
    return <Button accessibilityLabel={p.task().title} onPress={() => { selected.set(p.task().id); followup.set(Personal.draft(`task-${p.task().id}`)); }} hoverStyle={{ backgroundColor: c.bubble }} style={{ paddingVertical: 7, paddingHorizontal: 6, borderRadius: 8 }}>
      <View style={row}><Text style={{ fontSize: 14, color: p.output ? "#578d76" : c.muted }}>{p.output ? "✓" : activeTask(p.task()) ? "◌" : "·"}</Text><Text style={{ flex: 1, fontSize: 14, color: c.text, numberOfLines: 1 }}>{p.task().title}</Text><Text style={{ fontSize: 11, color: c.muted }}>{status(p.task().status)}</Text></View>
    </Button>;
  }
  return <View onLayout={e => viewport.set(e.bounds.size)} style={{ flex: 1, backgroundColor: c.paper }}>
    <View style={{ flex: 1, flexDirection: "row" }}>
    <If when={viewport().width >= 640 || rosterOpen()}><View testID="agent-roster" style={{ width: viewport().width >= 640 ? 188 : 148, paddingTop: 44, paddingHorizontal: 10, gap: 14, borderRightWidth: 1, borderColor: c.line, backgroundColor: c.card }}>
      <Text style={{ fontSize: 13, fontWeight: "600", paddingHorizontal: 8, color: c.muted }}>我的 Agent</Text>
      <Scroll style={{ flex: 1 }}><Each of={roster()}>{a => <Button testID={`agent-${a().name}`} accessibilityLabel={`打开 ${a().name}`} onPress={() => openAgent(a().id)} style={{ ...row, padding: 8, borderRadius: 12, backgroundColor: agentId() === a().id ? c.bubble : c.card }}>
        <Avatar name={a().name} tint={agentColor(a().id)} size={26} state="idle" static /><View style={{ flex: 1, gap: 3 }}><Text style={{ color: c.text, fontSize: 14 }}>{a().name}</Text><Text style={{ color: c.muted, fontSize: 11, numberOfLines: 1 }}>{a().activity || a().duty || status(a().status)}</Text></View>
      </Button>}</Each></Scroll>
    </View></If>
    <View style={{ flex: 1 }}>
    <If when={viewport().width < 640}><Action label="切换 Agent" onPress={() => rosterOpen.set(!rosterOpen())} /></If>
    <View style={{ height: 116, paddingTop: 28, alignItems: "center", justifyContent: "center" }}>
      <If when={panel() !== "profile"}><View style={{ alignItems: "center", gap: 3 }}>
        <View onFocusIn={() => avatarFocused.set(true)} onFocusOut={() => avatarFocused.set(false)}><Button testID="avatar" accessibilityLabel="打开事项面板" onPress={() => { selected.set(""); panel.set("profile"); }}><Avatar name={state()?.settings.name} tint={agentColor(agentId())} id="header-avatar" size={56} state={avatarActivity()} engaged={avatarFocused()} /></Button></View>
        <Button accessibilityLabel="编辑助手" hoverStyle={{ backgroundColor: c.bubble }} onPress={() => panel.set("identity")} style={{ paddingHorizontal: 10, paddingVertical: 2, borderRadius: 12, backgroundColor: c.card }}><Text style={{ fontSize: 12, color: c.text }}>{state()?.settings.name ?? "小满"}</Text></Button>
      </View></If>
    </View>
    <If when={notice() || connectionError() || state()?.error || ["connecting", "stopping"].includes(state()?.mainStatus ?? "")}><View style={{ ...row, paddingHorizontal: 20, paddingVertical: 8, backgroundColor: dark() ? "#392a28" : "#fbefec" }}><Text style={{ flex: 1, fontSize: 12, color: "#b45147", numberOfLines: 3 }}>{notice() || connectionError() || state()?.error || (state()?.mainStatus === "stopping" ? "正在等待停止确认。无响应时可强制重连，未确认的输入不会重发。" : "正在连接…")}</Text><Action id="reconnect" label={state()?.mainStatus === "stopping" ? "强制重连" : "重连"} onPress={() => { void act(() => Personal.reconnect(agentId())); }} /><Action label="设置" onPress={() => panel.set("settings")} /></View></If>
    <If when={mainMessages().length > 0} else={<View style={{ flex: 1, alignItems: "center", justifyContent: "center", gap: 10, paddingHorizontal: 28, paddingBottom: 72 }}><Text style={{ fontSize: 20, color: c.text }}>今天，想一起处理什么？</Text><Text style={{ fontSize: 14, color: c.muted }}>交代一件事，记住一个想法，或者随便聊聊。</Text></View>}>
      <List testID="messages" ref={list} each={mainMessages()} keyExtractor={m => m.id} estimatedItemSize={100} initialScrollAtEnd maintainVisibleContentPosition={{ autoscrollToBottomThreshold: 60 }} style={{ flex: 1 }} contentStyle={{ paddingTop: 10, paddingBottom: 12 }}>{item => <MessageRow message={item} />}</List>
    </If>
    <Each of={state()?.approvals.filter(a => a.status === "pending") ?? []}>{a => <View style={{ width: "92%", maxWidth: width(), alignSelf: "center", padding: 15, gap: 8, borderRadius: 16, borderWidth: 1, borderColor: "#bda580", backgroundColor: c.card }}><Text style={{ fontSize: 14, color: c.text }}>需要你确认</Text><Scroll style={{ maxHeight: 120 }}><Text style={{ fontSize: 11, color: c.muted }}>{a().detail}</Text></Scroll><View style={row}><Action label="拒绝" onPress={() => { void act(() => Personal.approve(agentId(), a().id, false)); }} /><Action label="仅批准本次" primary onPress={() => { void act(() => Personal.approve(agentId(), a().id, true)); }} /></View></View>}</Each>
    <If when={busy() || tasks().some(activeTask)}><View style={{ ...row, maxWidth: width() - 40, width: "90%", alignSelf: "center", justifyContent: "space-between", paddingTop: 6 }}><Text style={{ fontSize: 11, color: c.muted }}>{busy() ? "正在想…" : "正在推进你的事项"}</Text><Action label="查看进展" onPress={() => panel.set("profile")} /></View></If>
    <Composer />
    </View></View>
    <If when={panel() === "profile"}><Overlay onPressOutside={closePanel} onCancel={closePanel} style={{ position: "absolute", top: 60, right: 8, width: 300, maxWidth: "94%", maxHeight: viewport().height - 76, padding: 16, borderRadius: 16, borderWidth: 1, borderColor: c.line, backgroundColor: c.card, boxShadow: "0 8px 28px #00000018" }}>
      <View testID="task-panel" style={{ flexShrink: 1, gap: 12 }}>
        <View style={{ ...row, justifyContent: "flex-end", height: 16 }}><Action label="关闭事项面板" icon="×" onPress={closePanel} /></View>
        <Scroll style={{ flexShrink: 1 }} contentStyle={{ gap: 18 }}>
          <If when={selected()} else={<View style={{ gap: 20 }}>
            <View style={{ ...row, gap: 12 }}><Avatar name={state()?.settings.name} tint={agentColor(agentId())} id="profile-avatar" size={64} state={avatarActivity()} /><View style={{ flex: 1, gap: 5 }}><Text style={{ fontSize: 18, fontWeight: "600", color: c.text }}>{state()?.settings.name ?? "小满"}</Text><Text style={{ fontSize: 13, color: c.muted }}>{avatarLabels[avatarActivity()]}</Text></View></View>
            <View style={{ gap: 6 }}><Text style={{ fontSize: 12, color: c.muted }}>最近活动</Text><If when={!tasks().length}><Text style={{ fontSize: 14, color: c.muted, paddingVertical: 8 }}>暂时没有新的待办</Text></If><Each of={tasks().slice(0, showAll() ? undefined : 5)}>{t => <TaskRow task={t} />}</Each><If when={tasks().length > 5}><Action label={showAll() ? "收起" : "查看全部"} onPress={() => showAll.set(!showAll())} /></If></View>
            <View style={{ gap: 6 }}><Text style={{ fontSize: 12, color: c.muted }}>最近输出</Text><If when={!tasks().some(t => t.status === "completed")}><Text style={{ fontSize: 14, color: c.muted, paddingVertical: 8 }}>完成的输出会显示在这里</Text></If><Each of={tasks().filter(t => t.status === "completed").slice(0, 3)}>{t => <TaskRow task={t} output />}</Each></View>
            <View style={{ ...row, borderTopWidth: 1, borderColor: c.line, paddingTop: 8, justifyContent: "space-between" }}><Action label="记住的事" onPress={() => panel.set("memory")} /><Action label="助手设置" onPress={() => panel.set("settings")} /></View>
          </View>}><TaskDetail task={task} /></If>
        </Scroll>
      </View>
    </Overlay></If>
    <If when={reply()}><Dialog testID="reply-panel" accessibilityLabel="引用回复面板" onOpen={() => replyInput?.focus()} onClose={() => mainInput?.focus()} onOpenChange={e => { if (!e.open) closeReply(); }} backdropStyle={{ backgroundColor: "transparent" }}
      style={{ position: "absolute", bottom: 8, left: Math.max(8, (viewport().width - width()) / 2), width: Math.min(width(), viewport().width - 16), maxHeight: Math.min(viewport().height * (viewport().width <= 720 ? 0.60 : 0.52), 480), borderRadius: 28, borderWidth: 1, borderColor: c.line, backgroundColor: c.paper, boxShadow: "0 12px 28px #00000025", paddingTop: 8 }}>
      <View style={{ ...row, paddingHorizontal: 18, justifyContent: "space-between" }}><Text style={{ fontSize: 12, color: c.muted }}>引用回复</Text><Action label="关闭引用回复" icon="×" onPress={closeReply} /></View>
      <View style={{ marginHorizontal: 22, marginBottom: 10, paddingLeft: 12, borderLeftWidth: 3, borderColor: c.accent }}><Text style={{ fontSize: 14, lineHeight: 20, color: c.muted, numberOfLines: 3 }}>{reply()?.text}</Text></View>
      <If when={replies().length > 0}><List ref={replyList} testID="reply-messages" each={replies()} keyExtractor={m => m.id} estimatedItemSize={90} initialScrollAtEnd maintainVisibleContentPosition={{ autoscrollToBottomThreshold: 60 }} style={{ height: Math.min(210, viewport().height * 0.25), flexShrink: 1 }}>{m => <MessageRow message={m} thread />}</List></If>
      <Composer inReply />
    </Dialog></If>
    <If when={(panel() === "settings" || panel() === "identity") && state()}><SettingsPanel value={state()?.settings ?? { name: "小满", duty: "", kernel: "wuu", workspace: "", piPath: "pi", codexPath: "codex", provider: "", model: "" }} identity={panel() === "identity"} save={s => Personal.saveSettings(agentId(), s)} close={closePanel} /></If>
    <If when={panel() === "memory"}><Dialog testID="memory-panel" accessibilityLabel="记忆" onOpenChange={e => { if (!e.open) closePanel(); }} backdropStyle={{ backgroundColor: "#00000025" }} style={{ width: 480, maxWidth: "92%", maxHeight: "80%", padding: 24, gap: 18, borderRadius: 24, backgroundColor: c.card }}>
      <View style={row}><Text style={{ flex: 1, fontSize: 18, color: c.text }}>记住的事</Text><Action label="关闭记忆" icon="×" onPress={closePanel} /></View>
      <Scroll style={{ flexShrink: 1 }} contentStyle={{ gap: 12 }}><If when={!state()?.memories.length}><Text style={{ fontSize: 14, lineHeight: 22, color: c.muted }}>还没有记住的事。告诉我你的偏好，下次聊天时我会带上它。</Text></If><Each of={state()?.memories ?? []}>{m => <View style={{ gap: 4 }}><Text style={{ fontSize: 14, color: c.text }}>{m().text}</Text><Action label="忘记" onPress={() => { void act(() => Personal.removeMemory(agentId(), m().id)); }} /></View>}</Each></Scroll>
      <Field label="希望我长期记住…" focus value={memoryDraft()} onChange={memoryDraft.set} /><Action label="记住" primary disabled={!memoryDraft().trim()} onPress={() => { void act(async () => { await Personal.send(agentId(), Personal.newId(), `请记住：${memoryDraft()}`, ""); memoryDraft.set(""); closePanel(); }); }} />
    </Dialog></If>
  </View>;
}
mount(App);
