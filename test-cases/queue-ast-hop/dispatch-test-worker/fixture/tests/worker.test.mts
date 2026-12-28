import { Worker } from "bullmq";

new Worker("mail", async (job) => {
  if (job.name === "send") return handle(job.data);
  dispatch(job);
});
