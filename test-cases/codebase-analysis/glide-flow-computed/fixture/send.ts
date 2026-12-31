import { FlowProducer } from "glide-mq";
const connection = { addresses: [{ host: "127.0.0.1", port: 6379 }] };
const flow = new FlowProducer({ connection });

export function submit(key: string) {
  return flow.add({
    queueName: "print", name: "render", data: {},
    children: [
      { queueName: "layout", name: "cover", data: {}, [key]() { return 1; } },
    ],
    [key]: 1,
  });
}
