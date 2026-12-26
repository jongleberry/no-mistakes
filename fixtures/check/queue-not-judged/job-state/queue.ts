import { Queue } from "bullmq";

export const mail = new Queue(process.env.QUEUE_NAME!);
