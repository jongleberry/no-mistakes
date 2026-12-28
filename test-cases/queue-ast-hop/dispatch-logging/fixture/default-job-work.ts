import { Queue, Worker } from "bullmq";

const queue = new Queue("default-job-work");
queue.add("send", {});
queue.add("invoice", {});
new Worker("default-job-work", async (job) => {
  switch (job.name) {
    case "send":
      return send(job.data);
    default:
      job.process(job.data);
  }
});
