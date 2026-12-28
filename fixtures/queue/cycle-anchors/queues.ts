import { Queue } from "bullmq";

export const alpha = new Queue("alpha");
export const beta = new Queue("beta");
export const sink = new Queue("sink");
