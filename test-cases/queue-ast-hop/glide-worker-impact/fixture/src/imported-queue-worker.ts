import { Worker } from "glide-mq";
new Worker("beta", async (job) => {
  if (job.name === "imported-queue-replacement") return job.data;
});
