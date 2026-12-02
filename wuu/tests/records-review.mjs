import assert from "node:assert/strict";
import { spawnSync } from "node:child_process";
import { test } from "node:test";
import { fileURLToPath } from "node:url";

function invoke(helper, args) {
  const result = spawnSync(process.execPath, [fileURLToPath(new URL("../" + helper + ".mjs", import.meta.url))],
    { input:JSON.stringify(args), encoding:"utf8" });
  assert.equal(result.status,0,result.stderr);
  return JSON.parse(result.stdout);
}
test("Wuu record preserves source and executor across restart, rejects false evidence and foreign records",()=>{
  const first = {agent_id:"jun", session_id:"wuu-1", text:"喜欢薄荷绿", source:"喜欢薄荷绿",
    message:{id:"m1",seq:1,role:"user",text:"请记住我喜欢薄荷绿",at:"1760000000"}, records:[]};
  const saved=invoke("memory",first);
  assert.ok(saved.ok,saved.error);
  assert.equal(saved.record.sources[0].ref,"personal-message:agent-jun:1");
  assert.equal(saved.record.contributions[0].executor_session_id,"wuu-1");
  assert.deepEqual(invoke("memory",{...first,session_id:"codex-2",records:[saved.record]}),saved);
  assert.equal(invoke("memory",{...first,source:"喜欢白色"}).ok,false);
  assert.equal(invoke("memory",{...first,message:{...first.message,role:"assistant"}}).ok,false);
  assert.equal(invoke("memory",{...first,agent_id:"lan",records:[saved.record]}).ok,false);
});
test("original Wuu controller review checks run, requirement revision and evidence",()=>{
  const binding={task_id:"task-1",requirements_revision:3,worker_request_id:"run-7"};
  const input={...binding,decision:"accept",summary:"验收通过",evidence:["测试输出 PASS"]};
  assert.ok(invoke("review",{input,binding}).ok);
  assert.equal(invoke("review",{input:{...input,requirements_revision:2},binding}).ok,false);
  assert.equal(invoke("review",{input:{...input,worker_request_id:"run-6"},binding}).ok,false);
  assert.equal(invoke("review",{input:{...input,evidence:[]},binding}).ok,false);
});
