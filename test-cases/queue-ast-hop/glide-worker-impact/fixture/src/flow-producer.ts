import { FlowProducer } from "glide-mq";
const flow = new FlowProducer();
export const enqueue = () => flow.add({
  name: "parent",
  queueName: "beta",
  children: [{ name: "flow-child", queueName: "alpha", data: {} }],
});
