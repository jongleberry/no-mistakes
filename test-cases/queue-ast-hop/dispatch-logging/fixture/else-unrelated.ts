import { Queue, Worker } from "bullmq";

const queue = new Queue("else-unrelated");
queue.add("send", {});
queue.add("invoice", {});
new Worker("else-unrelated", async (job) => {
  if (job.name === "send") return send(job.data);
  else {
    service.warn("x");
  }
});
