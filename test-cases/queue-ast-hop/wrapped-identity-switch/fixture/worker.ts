import { Worker } from "bullmq";
function withLogging(process) {
  return process;
}

new Worker("q", withLogging(async (job) => {
  switch (job.name) {
    case "send-email":
      return send(job.data);
  }
}));
