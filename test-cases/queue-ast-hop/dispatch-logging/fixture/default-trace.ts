import { Queue, Worker } from "bullmq";

const queue = new Queue("default-trace");
queue.add("send", {});
queue.add("invoice", {});
new Worker("default-trace", async (job) => {
  switch (job.name) {
    case "send":
      return send(job.data);
    default:
      deps.log.trace(job.name);
  }
});
