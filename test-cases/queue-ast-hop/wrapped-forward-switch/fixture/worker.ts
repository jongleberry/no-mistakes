import { Worker } from "bullmq";
function withLogging(process) {
  return async (job) => {
    console.log(job.id);
    return process(job);
  };
}

new Worker("q", withLogging(async (job) => {
  switch (job.name) {
    case "send-email":
      return send(job.data);
  }
}));
