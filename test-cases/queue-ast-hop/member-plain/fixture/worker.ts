import { Queue, Worker } from "bullmq";
export const queue = new Queue("letters");
new Worker("letters", async (job) => {
  if (job.name === "deliver") return true;
});
