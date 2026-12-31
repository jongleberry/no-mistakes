import { FlowProducer, Queue } from "glide-mq";
const flow = new FlowProducer();
const queue = new Queue("mail");
flow.add({ queueName: "mail", name: "send", ...(delay ? { opts } : undefined), children: [
  { queueName: "mail", name: "child", ...(delay ? { opts } : void 0) },
  { queueName: "mail", name: "logical", ...(delay && { opts }) },
] });
queue.upsertJobScheduler("tick", {}, { name: "timer", ...(delay ? { opts } : undefined) });
function shadow(undefined: object) {
  flow.add({ queueName: "mail", name: "shadow", ...(delay ? { opts } : undefined) });
}
flow.add({ queueName: "mail", name: "old", ...(delay ? { name: "new" } : {}) });
flow.add({ queueName: "mail", name: "route", ...(delay && { queueName: "print" }) });
flow.add({ queueName: "mail", name: "parent", children: [{ queueName: "mail", name: "first" }],
  ...(delay ? { children: [{ queueName: "mail", name: "second" }] } : undefined) });
queue.upsertJobScheduler("clock", {}, { name: "early", ...(delay && { name: "late" }) });
flow.add({ queueName: "mail", name: "opaque", ...(delay ? { children: items } : {}) });
