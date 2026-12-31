import { Worker } from "glide-mq";
new Worker("alpha", async (job) => {
  if (job.name === "replacement") return job.data;
});
