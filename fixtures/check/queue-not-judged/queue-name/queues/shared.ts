import { Queue } from "bullmq";

const sharedQueue = new Queue(process.env.SHARED_QUEUE!);

export { sharedQueue as queue };
