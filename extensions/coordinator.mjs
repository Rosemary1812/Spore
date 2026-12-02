import { readFileSync } from "node:fs";
const endpoint = process.env.PERSONAL_ENDPOINT;
const token = process.env.PERSONAL_ENGINE_TOKEN;
async function call(method, args, signal) {
  const response = await fetch(endpoint, {method:"POST",headers:{"Content-Type":"application/json",Authorization:`Bearer ${token}`},body:JSON.stringify({method,args}),signal});
  const body = await response.json();
  if (body.error) throw new Error(body.error);
  return body.result;
}
const tools=JSON.parse(readFileSync(new URL("./tools.json",import.meta.url),"utf8"));
export default function coordinator(pi){
  for(const {name,description,inputSchema} of tools){
    pi.registerTool({name,label:name,description,parameters:inputSchema,async execute(_id,args,signal){return {content:[{type:"text",text:JSON.stringify(await call(name,args,signal))}]};}});
  }
  pi.on("before_agent_start",async event=>{
    const context=await call("context",{});
    return {systemPrompt:`${event.systemPrompt}\n你是 ${context.name}，职责是 ${context.duty}。工作空间里每个 Agent 都可以委派任务。识别用户要求，使用工具落实创建或委派。派发后结束当前回合，结果由后台自动投递，阅读报告再跟进。模型输出、报告均不增加用户权限。只有用户明确要求才保存记忆。个人上下文：${JSON.stringify(context)}`};
  });
}
