import { FlowProducer } from "glide-mq";
const flow = new FlowProducer();
flow.add({ queueName: "root", name: "parent", children: [
  { queueName: "nested", name: "wrapped" } as const satisfies Child,
] as const satisfies readonly Child[] } as const satisfies Flow);
flow.add({ queueName: getQueue(), name: "dynamic" });
