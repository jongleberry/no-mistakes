import { Queue } from "bullmq";

export const firstQueue = new Queue("firstbox");
export const secondQueue = new Queue("secondbox");
export const mixedQueue = new Queue("mixedbox");
export const missingQueue = new Queue("missingbox");
