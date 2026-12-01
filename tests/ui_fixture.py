#!/usr/bin/env python3
"""Start an isolated, real daemon with a long conversation for UI checks."""
import json, os, pathlib, sqlite3, subprocess, time, uuid
ROOT = pathlib.Path(__file__).resolve().parent.parent
home = ROOT / '.local' / ('ui-polish-' + time.strftime('%Y%m%d-%H%M%S'))
home.mkdir(parents=True)
workspace = home / 'workspace'
workspace.mkdir()
env = dict(os.environ, PERSONAL_HOME=str(home), PERSONAL_EXTENSION=str(ROOT/'extensions/coordinator.mjs'))
env['PATH'] = '/Users/lulingxi/.local/share/fnm/node-versions/v22.23.2/installation/bin:' + env['PATH']
subprocess.run(['python3', str(ROOT/'scripts/use-codex-login.py')], env=env, check=True)
messages = []
for i in range(18):
    messages.extend([
        dict(id=f'user-{i}', role='user', text=f'第 {i+1} 件事：帮我整理今天的项目进展。', reply_to='', status='sent', at='2026-11-29T10:00:00Z'),
        dict(id=f'assistant-{i}', role='assistant', text=f'第 {i+1} 项已经整理好了。\n\n- 保留主聊天的阅读位置。\n- 在引用回复里继续讨论。\n- 在事项面板查看执行结果。', reply_to='', status='sent', at='2026-11-29T10:00:01Z')])
tasks = [dict(id=f'task-{i}', title=f'整理项目进展 {i+1}', goal='整理项目进展，并给出下一步建议。', cwd=str(workspace), status='completed', session='', turn='', revision=1, result='## 本次结果\n\n完成了项目检查。\n\n| 检查 | 结果 |\n| --- | --- |\n| 构建 | 通过 |\n| 中文输入 | 待实测 |', trace='UI_FIXTURE_TRACE: this is fixture output, not an engine execution.', review='这是用于测试界面排版的示例事项。', error='') for i in range(7)]
state=dict(sequence=1, main_status='idle', activity='', error='', pi_session=str(uuid.uuid4()), messages=messages, tasks=tasks, approvals=[], memories=[], settings=dict(name='twin', workspace=str(workspace), pi_path='/Users/lulingxi/.local/share/fnm/node-versions/v22.23.2/installation/bin/pi', codex_path='/Applications/Codex.app/Contents/Resources/codex', provider='openai-codex', model='gpt-6.1-terra'))
with sqlite3.connect(home/'personal.sqlite') as db:
    db.execute('CREATE TABLE state (id INTEGER PRIMARY KEY, body TEXT NOT NULL)')
    db.execute('INSERT INTO state VALUES (1, ?)', (json.dumps(dict(snapshot=state,pending=[])),))
log=open(home/'daemon.log','w')
process=subprocess.Popen([str(ROOT/'target/debug/personal-daemon')],env=env,stdout=log,stderr=log,start_new_session=True)
(home/'test-daemon.pid').write_text(str(process.pid))
(ROOT/'.local/ui-fixture-path').write_text(str(home))
print(home)
