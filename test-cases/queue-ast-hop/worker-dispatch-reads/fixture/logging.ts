import { Worker } from "bullmq";

new Worker("q", async (job) => {
  console.log(job.name);
  await send(job.data);
});
