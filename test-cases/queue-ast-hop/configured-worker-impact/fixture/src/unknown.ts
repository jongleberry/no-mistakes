import { Worker } from "glide-mq";
new Worker("orders", async (job) => {
  if (job.name === job.data.kind) return job.data;
});
