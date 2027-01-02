import { Worker } from "bullmq";
new Worker("bull", async (job) => {
  if (job.name === "own") return job.data;
});
