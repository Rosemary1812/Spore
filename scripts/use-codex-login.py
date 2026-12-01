#!/usr/bin/env python3
"""Configure only Personal's private Pi profile; never print or copy credentials."""
import json
import os
from pathlib import Path
import shlex
root = Path(__file__).resolve().parent.parent
profile = Path(os.environ.get("PERSONAL_HOME", str(Path.home() / "Library/Application Support/PersonalNSH"))) / "pi-profile"
profile.mkdir(parents=True, exist_ok=True, mode=0o700)
path = profile / "models.json"
path.write_text(json.dumps({"providers": {"openai-codex": {"apiKey": "!python3 " + shlex.quote(str(root / "scripts/codex-access.py"))}}}))
path.chmod(0o600)
(profile / "auth.json").touch(mode=0o600, exist_ok=True)
if not (profile / "auth.json").read_text().strip():
    (profile / "auth.json").write_text("{}")
auth_path = profile / "auth.json"
auth = json.loads(auth_path.read_text())
old = auth.get("openai-codex", {})
if old.get("type") == "api_key" and old.get("key", "").startswith("!python3 ") and "codex-access.py" in old.get("key", ""):
    del auth["openai-codex"]
    auth_path.write_text(json.dumps(auth))
print("Personal will resolve the existing Codex login; credentials were not copied.")
