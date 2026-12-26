import { Queue } from "bullmq";

const shared = new Queue(process.env.SHARED_QUEUE!);

export default shared;
