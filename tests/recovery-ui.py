#!/usr/bin/env python3
"""Native NSH interaction against the real daemon, with fault-injected Pi only."""
import os
from pathlib import Path
import subprocess
from recovery import Recovery, ROOT

probe = Recovery()
probe.setUp()
try:
    (probe.home/'pi-mode').write_text('connect-stall')
    probe.start()
    probe.wait(lambda: (probe.home/'pi-input.jsonl').exists())
    cli = os.environ.get('NSH_BIN', '/Users/lulingxi/Coding/ContactSheet/toolchain/nsh/target/debug/nsh')
    result = subprocess.run([cli, 'test', 'app/Recovery.test.tsx'], cwd=ROOT, env=probe.env)
    if result.returncode: raise SystemExit(result.returncode)
    probe.wait(lambda: any(v.get('type') == 'prompt' and v.get('message') == '重连后的新请求' for v in probe.inputs()))
    assert (probe.home/'pi-launches').read_text() == '2'
    print('PASS native reconnect button and a new prompt on the replacement Pi')
finally:
    probe.tearDown()
