# Tidepool

独立的 macOS Agent 工作空间。首次打开直接与小满聊天。你可以说“建一个叫阿青的设计 Agent，让它列出检查相册动效的三项工作”，也可以从侧栏打开阿青，直接补充要求。点击顶部名字编辑身份；点击海洋吉祥物查看事项、报告和设置。在助手设置里为当前 Agent 选择 Wuu、Codex、Claude 或 Pi 内核。

## 从源码运行

本分支使用 Wuu 提取代码、本地 Rust 后台和 NSH 客户端。开发启动会构建自研内核和后台，再打开原生窗口。

```sh
./scripts/personal run
```

需要 Go、Rust、Node、Python 3 与 NSH 开发工具。NSH 源码检出到 `toolchain/nsh`，版本为 `4a114852947a3ed486ad90b9d2dd22a0487a15f7`。本机脚本默认使用 ContactSheet 安装的工具链，其他环境通过 `NSH_BIN`、`PERSONAL_CARGO_HOME` 和 `PERSONAL_RUSTUP_HOME` 指定路径。Wuu 自研内核运行自己的工具循环，并借用本机 Codex 登录访问模型。外部内核需要对应 CLI 及有效登录。

开发数据默认保存在当前工作树的 `.local/workspace-data`，可用 `PERSONAL_HOME` 覆盖。不同数据目录可以分别运行。切换聊天保留独立草稿；切换内核保留 Agent 身份和事项，原生引擎会话按内核绑定。关闭客户端窗口后后台继续工作。停止任务、退出空闲后台可通过同一数据目录运行：

```sh
./scripts/personal rpc shutdown
./scripts/personal rpc daemon_exit
```

## 验证

```sh
./scripts/personal check
./scripts/personal test
./scripts/personal avatar-test
python3 tests/agent_workspace.py --primary wuu --worker codex
python3 tests/agent_handoff.py
python3 tests/agent_chain.py
```

真实引擎测试使用临时工作目录并消耗模型额度。委派测试核查执行者写出的文件、审阅结果、身份与重启后的事项。内核交接测试在执行者工作时切换委托方内核，核对投递次数。测试前运行一次开发启动，或分别构建 Wuu 和 Rust 后台。

早期 Pi 主助手预览的记录仍在 docs 中；当前分支使用新的工作空间数据结构。开发验收以本分支的代码和实测记录为准。

[P0 至 P3 验收记录](docs/p3-acceptance.md) · [Wuu 提取范围和来源](wuu/README.md)
