import { Queue, Worker } from "bullmq";

const queue = new Queue("before-unrelated");
queue.add("send", {});
queue.add("invoice", {});
new Worker("before-unrelated", async (job) => {
  service.warn("x");
  if (job.name === "send") return send(job.data);
});
