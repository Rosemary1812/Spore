#!/usr/bin/env python3
"""Translate a single Pi-style coordinator turn to a native external agent."""
import json
import os
from pathlib import Path
import queue
import shutil
import signal
import socketserver
import subprocess
import sys
import tempfile
import threading
import uuid

from workspace_tools import BridgeRequest, instructions, invoke, schema

OUTPUT_LOCK = threading.Lock()


def emit(kind, **fields):
    with OUTPUT_LOCK:
        print(json.dumps(dict(type=kind, **fields), ensure_ascii=False), flush=True)


def activity(name):
    emit('tool_execution_start', toolName=name)


def pipe_reader(stream, events, source):
    try:
        for line in stream:
            events.put((source, json.loads(line)))
    except (ValueError, OSError) as exc:
        events.put(('failure', str(exc)))
    finally:
        events.put((source, None))


class LostConnection(Exception):
    """The native engine disappeared before reporting a final outcome."""


class Adapter:
    def __init__(self):
        self.kernel = os.environ['PERSONAL_KERNEL']
        self.binary = os.environ.get('PERSONAL_' + self.kernel.upper()) or self.kernel
        directory = Path(os.environ['PERSONAL_AGENT_DIR'])
        directory.mkdir(exist_ok=True, parents=True)
        binding = str(uuid.UUID(os.environ['PERSONAL_AGENT_SESSION']))
        self.state = directory / (self.kernel + '-' + binding + '.json')
        self.binding = binding
        self.events = queue.Queue()
        self.proc = None
        self.approvals = {}
        self.cancelled = False
        self.text = ''

    def start(self, args):
        env = {k: v for k, v in os.environ.items() if not k.startswith('PERSONAL_')}
        self.proc = subprocess.Popen([self.binary] + args, stdin=subprocess.PIPE,
                                     stdout=subprocess.PIPE, text=True, env=env,
                                     start_new_session=True)
        threading.Thread(target=pipe_reader, args=(self.proc.stdout, self.events, 'cli'),
                         daemon=True).start()

    def close(self):
        if self.proc:
            if self.proc.stdin:
                self.proc.stdin.close()
            try:
                os.killpg(self.proc.pid, signal.SIGTERM)
            except ProcessLookupError:
                pass
            try:
                self.proc.wait(timeout=2)
            except subprocess.TimeoutExpired:
                os.killpg(self.proc.pid, signal.SIGKILL)
                self.proc.wait()

    def save(self, native):
        tmp = self.state.with_suffix('.tmp')
        tmp.write_text(json.dumps({'session': native}))
        tmp.replace(self.state)

    def send(self, **message):
        self.proc.stdin.write(json.dumps(message) + '\n')
        self.proc.stdin.flush()

    def approval(self, method, detail, callback):
        key = str(uuid.uuid4())
        self.approvals[key] = callback
        emit('extension_ui_request', id=key, method='confirm', title=method,
             message=method + '\n' + json.dumps(detail, ensure_ascii=False))

    def receive(self):
        while True:
            source, msg = self.events.get()
            if source == 'failure':
                raise LostConnection(msg)
            if source == 'cli':
                if msg is None:
                    raise LostConnection('引擎连接中断，执行状态待核查')
                return msg
            if msg is None:
                raise SystemExit(0)
            if msg.get('type') == 'abort':
                self.cancelled = True
                return None
            if msg.get('type') == 'extension_ui_response':
                cb = self.approvals.pop(msg.get('id'), None)
                if cb:
                    cb(msg.get('confirmed') is True and not msg.get('cancelled'))

    def delta(self, chunk):
        self.text += chunk
        emit('message_update', assistantMessageEvent={'type': 'text_delta', 'delta': chunk})

    def codex(self, message, system):
        self.start(['app-server'])
        params = {'clientInfo': {'name': 'personal_workspace', 'version': '1'},
                  'capabilities': {'experimentalApi': True}}
        self.send(id='init', method='initialize', params=params)
        thread = None
        turn_id = None
        turn_requested = False
        while True:
            rpc = self.receive()
            if rpc is None:
                if turn_id:
                    self.send(id='interrupt', method='turn/interrupt',
                              params={'threadId':thread, 'turnId':turn_id})
                elif not turn_requested:
                    return
                continue
            method, rid, p = rpc.get('method'), rpc.get('id'), rpc.get('params', {})
            if method is None and 'error' in rpc:
                raise RuntimeError(str(rpc['error'].get('message', rpc['error'])))
            if method is None and rid == 'init':
                self.send(method='initialized', params={})
                options = {'cwd': os.getcwd(), 'approvalPolicy': 'on-request',
                           'approvalsReviewer': 'user', 'sandbox': 'workspace-write',
                           'developerInstructions': system}
                if self.state.exists():
                    options['threadId'] = json.loads(self.state.read_text())['session']
                    self.send(id='thread', method='thread/resume', params=options)
                else:
                    options['dynamicTools'] = [dict(tool, type='function') for tool in schema()]
                    self.send(id='thread', method='thread/start', params=options)
            elif method is None and rid == 'thread':
                thread = rpc['result']['thread']['id']
                self.save(thread)
                turn_requested = True
                self.send(id='turn', method='turn/start', params={
                    'threadId': thread, 'input': [{'type': 'text', 'text': message}],
                    'effort': 'low'})
            elif method is None and rid == 'turn':
                turn_id = rpc['result']['turn']['id']
                if self.cancelled:
                    self.send(id='interrupt', method='turn/interrupt',
                              params={'threadId':thread, 'turnId':turn_id})
            elif method == 'item/tool/call':
                try:
                    activity(p['tool'])
                    content, ok = invoke(p['tool'], p['arguments']), True
                except Exception as exc:
                    content, ok = str(exc), False
                self.send(id=rid, result={'success': ok, 'contentItems': [
                    {'type': 'inputText', 'text': content}]})
            elif method in ('item/commandExecution/requestApproval', 'item/fileChange/requestApproval'):
                self.approval(method, p, lambda accept, i=rid: self.send(
                    id=i, result={'decision': 'accept' if accept else 'decline'}))
            elif rid is not None and method:
                self.send(id=rid, error={'code': -32601, 'message': 'Unsupported Personal request'})
            elif method == 'item/agentMessage/delta':
                self.delta(p['delta'])
            elif method == 'item/completed' and p['item']['type'] == 'agentMessage':
                self.text = p['item']['text']
            elif method == 'turn/completed':
                turn = p['turn']
                self.cancelled = turn['status'] == 'interrupted'
                if turn['status'] == 'interrupted':
                    return
                if turn['status'] != 'completed':
                    raise RuntimeError(str(turn.get('error') or turn['status']))
                return

    def claude(self, message, system):
        # The CLI receives a private, per-turn broker socket, never the daemon capability.
        with tempfile.TemporaryDirectory(prefix='personal-claude-', dir='/tmp') as tmp:
            address = tmp + '/mcp'
            with socketserver.ThreadingUnixStreamServer(address, BridgeRequest) as bridge:
                bridge.activity = activity
                threading.Thread(target=bridge.serve_forever, daemon=True).start()
                mcp = {'mcpServers': {'personal': {'command': sys.executable, 'args': [
                    str(Path(__file__).with_name('workspace_tools.py').resolve()), address]}}}
                args = ['-p', '--verbose', '--input-format', 'stream-json', '--output-format',
                        'stream-json', '--include-partial-messages', '--permission-prompts', 'host',
                        '--permission-prompt-tool', 'stdio',
                        '--append-system-prompt', system, '--strict-mcp-config', '--mcp-config',
                        json.dumps(mcp), '--allowedTools',
                        ','.join('mcp__personal__' + t['name'] for t in schema())]
                args += ['--resume' if self.state.exists() else '--session-id', self.binding]
                self.start(args)
                self.send(type='user', session_id=self.binding,
                          message={'role': 'user', 'content': message}, parent_tool_use_id=None)
                try:
                    while True:
                        msg = self.receive()
                        if msg is None:
                            return
                        kind = msg['type']
                        if kind == 'stream_event':
                            delta = msg['event'].get('delta', {})
                            if delta.get('type') == 'text_delta':
                                self.delta(delta['text'])
                        elif kind == 'control_request':
                            detail = msg['request']
                            rid = msg['request_id']
                            if detail.get('subtype') == 'can_use_tool':
                                def answer(accept, i=rid, data=detail):
                                    response = ({'behavior':'allow','updatedInput':data['input']}
                                                if accept else {'behavior':'deny','message':'用户拒绝'})
                                    self.send(type='control_response', response={
                                        'subtype':'success','request_id':i,'response':response})
                                self.approval(detail['tool_name'], detail['input'], answer)
                            else:
                                self.send(type='control_response', response={
                                    'subtype':'error', 'request_id':rid, 'error':'Unsupported request'})
                        elif kind == 'assistant':
                            self.save(self.binding)
                        elif kind == 'result':
                            if msg.get('is_error') or msg.get('subtype') != 'success':
                                raise RuntimeError(str(msg.get('result') or msg.get('errors') or msg['subtype']))
                            self.text = msg.get('result') or self.text
                            self.save(self.binding)
                            return
                finally:
                    bridge.shutdown()

    def run(self):
        # A fresh wrapper handles a single turn. The engine's durable native
        # thread belongs to the agent binding and is resumed by the next wrapper.
        threading.Thread(target=pipe_reader, args=(sys.stdin, self.events, 'parent'),
                         daemon=True).start()
        while True:
            _, msg = self.events.get()
            if msg is None:
                return
            kind = msg['type']
            if kind == 'get_state':
                if not shutil.which(self.binary):
                    emit('response', command=kind, id=msg['id'], success=False,
                         error=f'找不到 {self.kernel} 程序 {self.binary}')
                    return
                emit('response', command=kind, id=msg['id'], success=True,
                     data={'model': {'provider': self.kernel, 'id': 'CLI 默认'}})
            elif kind == 'prompt':
                emit('response', command=kind, id=msg['id'], success=True)
                emit('message_start', message={'role':'assistant'})
                error = ''
                try:
                    system = instructions()
                    if self.kernel == 'codex':
                        self.codex(msg['message'], system)
                    elif self.kernel == 'claude':
                        self.claude(msg['message'], system)
                    else:
                        raise ValueError('未知外部内核')
                except LostConnection as exc:
                    print(str(exc), file=sys.stderr, flush=True)
                    return  # EOF makes the daemon record an unknown execution.
                except Exception as exc:
                    error = str(exc)
                finally:
                    self.close()
                emit('message_end', message={'role':'assistant','content':self.text,'errorMessage':error})
                emit('agent_settled', aborted=self.cancelled)
                return
            elif kind == 'abort':
                emit('response', command=kind, id=msg['id'], success=True)
                emit('agent_settled', aborted=True)
                return


if __name__ == '__main__':
    adapter = Adapter()
    def shutdown(sig, frame):
        raise SystemExit(128 + sig)
    signal.signal(signal.SIGTERM, shutdown)
    adapter.run()
