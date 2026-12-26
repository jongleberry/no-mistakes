import { FlowProducer, Queue } from "bullmq";

declare const queueName: string;

export const mail = new Queue("mail");
const flow = new FlowProducer();

await flow.add({ name: "welcome", queueName, data: {} });
await flow.add({ name: "welcome", queueName: "mail", data: {}, opts: { attempts: 3 } });
