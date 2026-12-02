"""Personal tools shared by the Codex dynamic tool and Claude MCP transports."""
import json
import os
from pathlib import Path
import socketserver
import sys
from urllib import request


def schema():
    source = Path(__file__).resolve().parent.parent / 'extensions' / 'tools.json'
    return json.loads(source.read_text())


def workspace_call(method, args):
    endpoint = os.environ['PERSONAL_ENDPOINT']
    body = json.dumps({'method': method, 'args': args}).encode()
    req = request.Request(endpoint, body, {
        'Content-Type': 'application/json',
        'Authorization': 'Bearer ' + os.environ['PERSONAL_ENGINE_TOKEN'],
    })
    # The endpoint is a local daemon; never route its capability through a proxy.
    with request.build_opener(request.ProxyHandler({})).open(req, timeout=30) as reply:
        result = json.load(reply)
    if result.get('error'):
        raise ValueError(result['error'])
    return result['result']


def instructions():
    context = workspace_call('context', {})
    return ('你是 Personal 工作空间里的一个独立 Agent。用用户的语言回复。'
            '明确要求创建、派发、补充要求时调用对应工具；仅创建不会派发。'
            '派发成功后回复，不等待或轮询，执行者报告由后台送回。'
            '收到其他 Agent 委派时，自己执行该事项，用最终文字列出结果和证据，然后结束回合。'
            '后台会自动把最终文字交回委托方。只有委托方审阅，按报告中的请求编号与版本调用审阅工具。'
            '检查目标和证据后再记录审阅。仅应用户明确要求保存记忆。'
            '工作空间当前身份与上下文：' + json.dumps(context, ensure_ascii=False))


def invoke(name, args):
    if name not in {tool['name'] for tool in schema()}:
        raise ValueError('未知的 Personal 工具')
    return json.dumps(workspace_call(name, args), ensure_ascii=False)


class BridgeRequest(socketserver.StreamRequestHandler):
    def handle(self):
        command = json.loads(self.rfile.readline())
        try:
            name = command['name']
            self.server.activity(name)
            result = {'text': invoke(name, command['arguments'])}
        except Exception as exc:
            result = {'error': str(exc)}
        self.wfile.write((json.dumps(result) + '\n').encode())


def mcp_stdio(address):
    import socket
    for line in sys.stdin:
        rpc = json.loads(line)
        if 'id' not in rpc:
            continue
        reply = {'jsonrpc': '2.0', 'id': rpc['id']}
        method = rpc.get('method')
        if method == 'initialize':
            reply['result'] = {
                'protocolVersion': rpc['params']['protocolVersion'],
                'capabilities': {'tools': {}},
                'serverInfo': {'name': 'personal', 'version': '1'},
            }
        elif method == 'ping':
            reply['result'] = {}
        elif method == 'tools/list':
            reply['result'] = {'tools': schema()}
        elif method == 'tools/call':
            try:
                with socket.socket(socket.AF_UNIX) as sock:
                    sock.settimeout(40)
                    sock.connect(address)
                    sock.sendall((json.dumps(rpc['params']) + '\n').encode())
                    with sock.makefile('rb') as stream:
                        result = json.loads(stream.readline())
                content = result.get('text') or result.get('error', '空结果')
                failed = 'error' in result
            except Exception as exc:
                content, failed = str(exc), True
            reply['result'] = {'content': [{'type': 'text', 'text': content}], 'isError': failed}
        else:
            reply['error'] = {'code': -32601, 'message': 'Unknown MCP method'}
        print(json.dumps(reply), flush=True)


if __name__ == '__main__':
    mcp_stdio(sys.argv[1])
