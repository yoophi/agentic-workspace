import type { Meta, StoryObj } from "@storybook/react-vite";
import type { Agent } from "@yoophi/workbench-agent-chat";
import { AgentChatPanel } from "@/features/agent-chat";

// 서버 없이 패널 모양만 보여 주는 고정 값. 실제 값은 useDocumentAgent가 만든다.
const agent = {
  agents: [{ id: "claude", label: "Claude", models: [{ id: "opus", label: "Opus" }] }],
  agent: { id: "claude", label: "Claude", models: [{ id: "opus", label: "Opus" }] },
  model: "",
  session: {
    status: "ready",
    events: [
      { sequence: 1, event: { type: "userMessage", text: "이 문서를 요약해줘" } },
      { sequence: 2, event: { type: "agentMessage", text: "쇼핑 목록과 **영수증 보관** 안내가 담긴 문서입니다." } },
    ],
    permissions: [],
  },
  asking: [],
  queue: [],
  limits: [],
  loading: false,
  error: "",
  mcpUnavailable: false,
  connection: "connected",
  usage: undefined,
  select: () => undefined,
  submit: async () => true,
  respondPermission: () => undefined,
  refreshLimits: async () => undefined,
} as unknown as Agent;

const meta = {
  title: "Organisms/AgentChatPanel",
  component: AgentChatPanel,
  decorators: [
    (Story) => (
      <div className="h-[640px] w-[420px] border bg-card">
        <Story />
      </div>
    ),
  ],
  args: {
    agent,
    attachments: [],
    buildPrompt: (text) => text,
    onRemoveAttachment: () => undefined,
    onSent: () => undefined,
  },
} satisfies Meta<typeof AgentChatPanel>;

export default meta;
type Story = StoryObj<typeof meta>;

export const Conversation: Story = {};

export const WithAnnotations: Story = {
  args: {
    attachments: [
      { id: "a1", type: "change-request", selectedText: "onions", comment: "shallots로 바꿔주세요" },
      { id: "a2", type: "delete", selectedText: "Keep receipt", comment: "Remove this selection." },
    ],
  },
};

export const NoAgent: Story = {
  args: { agent: { ...agent, agents: [], agent: undefined, session: undefined } as unknown as Agent },
};
