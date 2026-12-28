import { Queue, Worker } from "bullmq";

const queue = new Queue("before-save");
queue.add("send", {});
queue.add("invoice", {});
new Worker("before-save", async (job) => {
  save(job.data);
  if (job.name === "send") return send(job.data);
});
