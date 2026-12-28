import { Queue, Worker } from "bullmq";

const queue = new Queue("tail-save");
queue.add("send", {});
queue.add("invoice", {});
new Worker("tail-save", async (job) => {
  if (job.name === "send") return send(job.data);
  save(job.data);
});
