import { RateLimitError, Worker } from "bullmq";
import { emailQueue } from "./queues";

export const welcome = (id: string) => emailQueue.add("welcome", { id });
export const remind = (id: string) => emailQueue.add("remind", { id });

export const emailWorker = new Worker("emails", async () => {
  throw new RateLimitError();
});

export const slowDown = () => emailWorker.rateLimit(1000);
