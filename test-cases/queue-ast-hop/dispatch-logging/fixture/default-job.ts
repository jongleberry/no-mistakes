import { Queue, Worker } from "bullmq";

const queue = new Queue("default-job");
queue.add("send", {});
queue.add("invoice", {});
new Worker("default-job", async (job) => {
  switch (job.name) {
    case "send":
      return send(job.data);
    default:
      await job.log("skipped");
  }
});
