import { Worker } from "bullmq";
function withLogging(process) {
  return process;
}

new Worker("q", withLogging(async (job) => {
  return send(job.data);
}));
