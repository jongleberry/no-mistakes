import { Worker } from "bullmq";

new Worker("q", (job) => {
  if (job.name === "a") return;
  dispatch(job);
});
