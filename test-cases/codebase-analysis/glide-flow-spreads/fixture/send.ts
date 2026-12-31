import { FlowProducer, Queue } from "glide-mq";
const connection = { addresses: [{ host: "127.0.0.1", port: 6379 }] };
const flow = new FlowProducer({ connection });
const queue = new Queue("print", { connection });
const target = { queueName: "layout", name: "page" } as const;
export function submit(delay: number) {
  const opts = { delay };
  queue.addBulk([{ name: "bulk", data: {}, ...(delay ? { opts } : {}) }]);
  return flow.add({
    queueName: "print", name: "render", data: {},
    children: [
      { queueName: "layout", name: "cover", data: {}, ...(delay ? { opts } : {}) },
      { queueName: "old", name: "draft", data: {}, ...target },
      { queueName: "old", name: "draft", data: {}, ...{ queueName: "layout", name: "index" } },
    ],
    ...(delay ? { opts } : {}),
  });
}
