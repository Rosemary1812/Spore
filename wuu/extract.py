"""Reproduce the Go dependency closure and built Personal bundle from pinned Wuu."""
import json
import subprocess
import sys
from pathlib import Path

root = Path(__file__).resolve().parent
upstream = Path(sys.argv[1]).resolve()
commit = "1bb7c71c4a24c40820fea0d78667941f269e68af"
def run(*args):
    return subprocess.check_output(args, cwd=upstream)
if run("git", "rev-parse", "HEAD").decode().strip() != commit:
    raise SystemExit(f"Check out Wuu {commit} before extracting")
packages = run("go", "list", "-deps", "-json", "./internal/agent", "./internal/providers/codex").decode()
files = {"go.mod", "go.sum", "LICENSE"}
decoder = json.JSONDecoder()
while packages.strip():
    package, stop = decoder.raw_decode(packages.lstrip())
    packages = packages.lstrip()[stop:]
    if not package.get("Module", {}).get("Main"):
        continue
    parent = Path(package["Dir"]).relative_to(upstream)
    for kind in ["GoFiles", "IgnoredGoFiles", "CgoFiles", "EmbedFiles", "SFiles", "CFiles", "HFiles"]:
        files.update(str(parent / f) for f in package.get(kind, []) if not f.endswith("_test.go"))
for file in sorted(files):
    dest = root / file
    dest.parent.mkdir(parents=True, exist_ok=True)
    dest.write_bytes(run("git", "show", f"{commit}:{file}"))
# Extract the executable portions of the Personal bundle without the plugin host.
bundle_path = "internal/plugin/bundled/personal/runtime.mjs"
bundle = run("git", "show", f"{commit}:{bundle_path}").decode()
def section(begin, end):
    return bundle[bundle.index(begin):bundle.index(end, bundle.index(begin))]
js = "// Extracted unchanged methods from Wuu; source revision is in extract.py.\n"
review = section("// plugins/personal/src/controller-review.ts", "// plugins/personal/src/prompt.ts")
(root / "controller-review.mjs").write_text(review + "export { controllerReviewDecision };\n")
js += section("// plugins/personal/src/prompt.ts", "\n}") + "\n}\n"
js += "const createHash6 = createHash;\n" + section("var now2 =", "var object2 =") + section("function text3(", "\n}") + "\n}\n"
js += "class PersonalBinding {\n" + section("  assertActive() {", "  async preferences() {") + section("  async bindAgent(agent) {", "  async resolve(sessionID) {") + "}\n"
(root / "cmd/personal-wuu/personal.inc.mjs").write_text(js)

records = section('var FILE_LOCK_SERVICE =', '\n') + '\n'
records += section('async function acquireFileLock(', 'async function handleRuntimeRequest(')
records += section('// plugins/personal/src/personal-records.ts', '// plugins/personal/src/routines.ts')
(root / 'personal-records.mjs').write_text(records + 'export { PersonalRecords };\n')
