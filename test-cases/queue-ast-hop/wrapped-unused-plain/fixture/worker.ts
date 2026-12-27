import { Worker } from "bullmq";
function withLogging(process) {
  return async () => {};
}

new Worker("q", withLogging(async (job) => {
  return send(job.data);
}));
