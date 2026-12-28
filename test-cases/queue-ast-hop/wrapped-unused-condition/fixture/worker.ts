import { Worker } from "bullmq";
const withLogging = (process) => async () => {};

new Worker("q", withLogging(async (job) => {
  if (job.name === "send-email") return send(job.data);
}));
