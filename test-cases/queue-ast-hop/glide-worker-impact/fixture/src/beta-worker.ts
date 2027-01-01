import { Worker } from "glide-mq";
new Worker("beta", async (job) => {
  if (job.name === "own") return job.data;
});
