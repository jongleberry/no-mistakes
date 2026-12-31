import { FlowProducer } from "glide-mq";
const flow = new FlowProducer();
flow.add({ queueName: "root", name: "parent", children: [
  { queueName: "maybe", name: "possible", ...overrides },
  { queueName: "linked", name: "reachable", ...overrides },
  { ...overrides, queueName: "sure", name: "certain" },
] });
flow.add({ children: [
  { queueName: "maybe", name: "spreadChild", children: [
    { queueName: "linked", name: "nestedLink" },
  ] },
], ...overrides, queueName: "root", name: "spreadRoot" });
flow.add({ children: [
  { queueName: "maybe", name: "computedChild" },
], [key]: value, queueName: "root", name: "computedRoot" });
flow.add({ ...overrides, queueName: "root", name: "last", children: [
  { queueName: "sure", name: "certainChild" },
] });
