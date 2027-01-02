import { FlowProducer, Queue, Worker } from "bullmq";
export class Jobs { static flow = new FlowProducer(); }
export const mail = new Queue("mail");
new Worker("mail", async () => {});
