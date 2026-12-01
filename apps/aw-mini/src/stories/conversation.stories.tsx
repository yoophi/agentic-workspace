import type { Meta, StoryObj } from "@storybook/react-vite";
import { MessageScrollerProvider } from "@/components/ui/message-scroller";
import { Thread } from "@/features/chat/thread";
import type { ChatSession } from "@yoophi/workbench-agent-client";
const meta = { title:"Organisms/aw-mini/Conversation",component:Thread,
 decorators:[(Story)=><div className="mx-auto max-w-3xl px-6 py-4" data-element="Chat"><MessageScrollerProvider><Story/></MessageScrollerProvider></div>]
} satisfies Meta<typeof Thread>;
export default meta;
const wide = Array.from({length:12},(_,i)=>"Column "+(i+1));
const answer = ["|"+wide.join("|")+"|","|"+wide.map(()=>"---").join("|")+"|","|"+wide.map(()=>"Wide table cell value").join("|")+"|","","```mermaid","flowchart LR","  A[Folder] --> B[Agent] --> C[Chat]","```"].join("\n");
const session: ChatSession = { id:"sample",agentId:"Codex",label:"Sample",status:"ready",lastSequence:5,historyIncomplete:false,messages:[],permissions:[],
 events:[
 {sequence:1,event:{type:"userMessage",text:"파일과 처리 흐름을 보여 줘."}},
 {sequence:2,event:{type:"thought",text:"\n\n**파일 확인**\n\n- 진입점 읽기"}},
 {sequence:3,event:{type:"tool",title:"Read file",toolCallId:"example",status:"completed",locations:["src/main.ts"],output:"export const count: number = 2;"}},
 {sequence:4,event:{type:"agentMessage",text:answer}},
 {sequence:5,event:{type:"lifecycle",status:"promptCompleted",message:"done"}}]};
export const Output:StoryObj<typeof meta> = {args:{session,onPermission:()=>{}}};
