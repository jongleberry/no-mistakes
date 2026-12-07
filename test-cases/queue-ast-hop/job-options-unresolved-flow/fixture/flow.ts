import { FlowProducer } from "bullmq";

declare const unresolved: object;
const flow = new FlowProducer();

flow.add({
  name: "opaque-parent",
  opts: { priority: 1 },
  ...unresolved,
  queueName: "items",
  children: [{ queueName: "items", name: "opaque-child", opts: {} }],
});

flow.add({
  name: "known-parent",
  opts: { priority: 1 },
  queueName: "items",
  children: [{ queueName: "items", name: "known-child", opts: {} }],
});

flow.add({
  name: "unrelated-method-parent",
  opts: { priority: 1 },
  queueName: "items",
  get unrelated() { return "unrelated"; },
  children: [{ queueName: "items", name: "unrelated-child", opts: {} }],
});

flow.add({
  name: "accessor-parent",
  opts: { priority: 1 },
  queueName: "items",
  get name() { return "dynamic-parent"; },
  children: [{ queueName: "items", name: "accessor-child", opts: {} }],
});
