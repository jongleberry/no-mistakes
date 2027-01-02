import { Worker } from "glide-mq";
new Worker("reports", async (job) => {
  if (job.name === "print") return job.data;
});
