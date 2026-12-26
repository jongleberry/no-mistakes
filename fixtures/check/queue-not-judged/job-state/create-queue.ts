import { Queue } from "bullmq";

export const createQueue = (name: string) => new Queue(name);
