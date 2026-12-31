import { FlowProducer } from "glide-mq";
const flow = new FlowProducer();
const shared = { children: [{ queueName: "press", name: "shared" }] };
const first = { ...shared, ...overrides, queueName: "press", name: "first" };
const last = { ...shared, queueName: "press", name: "last" };
const leaf = { queueName: "press", name: "literal" } as const;
const branch = { queueName: "press", name: "branch", children: [leaf, leaf] };
flow.add({ queueName: "press", name: "tree", children: [
  { ...first }, { ...last }, branch, branch,
] });
const pair = { queueName: "press", name: "pair", children: [branch, branch] };
const group = { queueName: "press", name: "group", children: [pair, pair] };
const layer = { queueName: "press", name: "layer", children: [group, group] };
flow.add({ queueName: "press", name: "dag", children: [layer, layer] });
