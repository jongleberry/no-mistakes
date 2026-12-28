import { Queue, Worker } from "bullmq";

const queue = new Queue("default-unknown");
queue.add("send", {});
queue.add("invoice", {});
new Worker("default-unknown", async (job) => {
  switch (job.name) {
    case "send":
      return send(job.data);
    default:
      sink.warn(job.data);
  }
});
