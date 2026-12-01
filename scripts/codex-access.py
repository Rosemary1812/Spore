#!/usr/bin/env python3
"""Resolve the active Codex access token for Pi without copying or refreshing it."""
import base64
import json
import os
from pathlib import Path
import sys
import time

path = Path(os.environ.get("CODEX_HOME", str(Path.home() / ".codex"))) / "auth.json"
data = json.loads(path.read_text())
access = data.get("tokens", {}).get("access_token", "")
if not access:
    sys.exit("Codex has no ChatGPT login. Run codex login first.")
payload = access.split(".")[1]
claims = json.loads(base64.urlsafe_b64decode(payload + "=" * (-len(payload) % 4)))
if claims.get("exp", 0) <= time.time() + 60:
    sys.exit("Codex login needs refresh. Open Codex, then reconnect Personal.")
print(access)
