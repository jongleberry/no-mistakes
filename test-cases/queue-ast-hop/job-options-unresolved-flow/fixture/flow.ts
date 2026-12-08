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
  queueName() { return "shadowed"; },
  name() { return "shadowed"; },
  children() { return []; },
  name: "known-parent",
  opts: {
    priority() { return 0; },
    removeOnComplete() { return true; },
    removeOnFail() { return false; },
    count() { return 1; },
    age() { return 1; },
    priority: 1,
  },
  queueName: "items",
  children: [{
    queueName() { return "shadowed"; },
    name() { return "shadowed"; },
    queueName: "items",
    name: "known-child",
    opts: {
      removeOnComplete() { return true; },
      removeOnFail() { return false; },
    },
  }],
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

flow.add({
  [Symbol("opaque")]() { return true; },
  name: "computed-method-parent",
  opts: {
    [Symbol("opaque")]() { return true; },
    priority: 1,
  },
  queueName: "items",
  children: [{ queueName: "items", name: "computed-method-child", opts: {} }],
});
