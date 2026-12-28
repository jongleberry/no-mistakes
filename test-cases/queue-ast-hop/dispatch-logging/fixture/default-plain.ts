import { Queue, Worker } from "bullmq";

const queue = new Queue("default-plain");
queue.add("send", {});
queue.add("invoice", {});
new Worker("default-plain", async (job) => {
  switch (job.name) {
    case "send":
      return send(job.data);
    default:
      refreshCache();
  }
});
