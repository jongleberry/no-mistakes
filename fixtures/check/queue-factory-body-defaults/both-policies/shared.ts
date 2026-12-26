import { Queue } from "bullmq";

export const shared = new Queue(process.env.SHARED_QUEUE!);
