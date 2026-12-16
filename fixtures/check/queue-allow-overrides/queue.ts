import { Queue, Worker } from "bullmq";

export const jobs = new Queue("jobs");
new Worker("jobs", async () => {});
