import { Queue, Worker } from "bullmq";

const queue = new Queue("default-console");
queue.add("send", {});
queue.add("invoice", {});
new Worker("default-console", async (job) => {
  switch (job.name) {
    case "send":
      return send(job.data);
    default:
      console.warn("unknown");
  }
});
