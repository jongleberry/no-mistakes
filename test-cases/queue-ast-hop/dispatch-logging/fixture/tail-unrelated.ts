import { Queue, Worker } from "bullmq";

const queue = new Queue("tail-unrelated");
queue.add("send", {});
queue.add("invoice", {});
new Worker("tail-unrelated", async (job) => {
  if (job.name === "send") return send(job.data);
  service.warn("x");
});
