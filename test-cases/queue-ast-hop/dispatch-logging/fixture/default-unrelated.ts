import { Queue, Worker } from "bullmq";

const queue = new Queue("default-unrelated");
queue.add("send", {});
queue.add("invoice", {});
new Worker("default-unrelated", async (job) => {
  switch (job.name) {
    case "send":
      return send(job.data);
    default:
      service.warn("x");
  }
});
