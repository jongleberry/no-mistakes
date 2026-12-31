import { FlowProducer } from "glide-mq";
const flow = new FlowProducer();
flow.add({ queueName: "root", name: "parent", children: [
  { queueName: "maybe", name: "possible", ...overrides },
  { queueName: "linked", name: "reachable", ...overrides },
  { ...overrides, queueName: "sure", name: "certain" },
] });
