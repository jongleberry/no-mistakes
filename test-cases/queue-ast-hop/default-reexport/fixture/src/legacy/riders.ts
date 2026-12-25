import { Queue } from "bullmq";

const riderQueue = new Queue("riders");

export default riderQueue;
