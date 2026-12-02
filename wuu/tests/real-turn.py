"""Exercise the independent native Wuu engine, with a scoped local tools endpoint."""
import json, os, subprocess, tempfile, threading
from http.server import BaseHTTPRequestHandler, ThreadingHTTPServer
from pathlib import Path

binary = Path(__file__).resolve().parents[1] / 'bin/personal-wuu'
seen = []
class Host(BaseHTTPRequestHandler):
    def do_POST(self):
        if self.headers.get('Authorization') != 'Bearer test-only':
            self.send_error(403)
            return
        request = json.loads(self.rfile.read(int(self.headers['Content-Length'])))
        seen.append(request['method'])
        if request['method'] == 'context':
            result = {'result': {'name':'小满', 'duty':'验收助手'}}
        elif request['method'] == 'agent_list':
            result = {'result': [{'name':'测试人员蓝莓七号','id':'blue-7'}]}
        else:
            result = {'error':'unsupported tool'}
        self.send_response(200)
        self.end_headers()
        self.wfile.write(json.dumps(result).encode())
    def log_message(self,*args):
        pass
server = ThreadingHTTPServer(('127.0.0.1',0),Host)
threading.Thread(target=server.serve_forever,daemon=True).start()
def turn(root, prompt):
    env = dict(os.environ, PERSONAL_ENDPOINT='http://127.0.0.1:%s/rpc'%server.server_port,PERSONAL_ENGINE_TOKEN='test-only',PERSONAL_AGENT_ID='fixture', PERSONAL_AGENT_SESSION='session-1', PERSONAL_AGENT_DIR=root)
    child = subprocess.Popen([binary],cwd=root,env=env,stdin=subprocess.PIPE,stdout=subprocess.PIPE,text=True)
    try:
        child.stdin.write(json.dumps({'id':'1','type':'prompt','message':prompt})+'\n')
        child.stdin.flush()
        final=''
        for line in child.stdout:
            item=json.loads(line)
            if item['type']=='message_end':
                assert not item['message'].get('errorMessage'), item['message'].get('errorMessage')
                final=item['message']['content']
            if item['type']=='agent_settled':
                break
        assert final, 'empty result'
        return final
    finally:
        child.stdin.close()
        child.wait(timeout=10)
try:
    with tempfile.TemporaryDirectory() as root:
        a=turn(root,'请实际调用 agent_list，告诉我唯一返回的 Agent 名字。')
        assert 'agent_list' in seen and '蓝莓七号' in a,(seen,a)
        bind=Path(root,'personal-binding-session-1.json').read_bytes()
        b=turn(root,'根据上一轮聊天，直接告诉我刚才你查到的那个名字，不需要再次调用工具。')
        assert '蓝莓七号' in b and seen.count('agent_list')==1,(b,seen)
        assert Path(root,'personal-binding-session-1.json').read_bytes()==bind
        print('PASS Wuu model tool call and process replacement history + identity resume',seen)
finally:
    server.shutdown()
