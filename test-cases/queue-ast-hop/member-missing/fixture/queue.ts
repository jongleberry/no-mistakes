import { Queue, Worker } from "bullmq";
export const mail = new Queue("letters");
new Worker("letters", async (job) => {
  if (job.name === "send") return true;
});
