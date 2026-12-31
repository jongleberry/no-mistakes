import { Producer, Queue, FlowProducer } from "glide-mq";
const connection = { addresses: [{ host: "127.0.0.1", port: 6379 }] };
const sender = new Producer("print", { connection });
await sender.add("label", {});
await sender.addBulk([{ name: "poster", data: {} }]);
const queue = new Queue("print", { connection });
await queue.addAndWait("proof", {});
await queue.upsertJobScheduler("timer", { every: 500 }, { name: "summary", data: {} });
const flow = new FlowProducer({ connection });
await flow.add({
  queueName: "print", name: "book", data: {},
  children: [{ queueName: "layout", name: "page", data: {} }],
});
