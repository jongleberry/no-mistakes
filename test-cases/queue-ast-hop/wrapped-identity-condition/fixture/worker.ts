import { Worker } from "bullmq";
function withLogging(process) {
  return process;
}

new Worker("q", withLogging(async (job) => {
  if (job.name === "send-email") return send(job.data);
}));
