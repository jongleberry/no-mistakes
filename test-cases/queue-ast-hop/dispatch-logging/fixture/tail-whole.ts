import { Queue, Worker } from "bullmq";

const queue = new Queue("tail-whole");
queue.add("send", {});
queue.add("invoice", {});
new Worker("tail-whole", async (job) => {
  if (job.name === "send") return send(job.data);
  log(job);
});
