import { Queue } from "bullmq";

export const jobs = new Queue(process.env.QUEUE_NAME);
