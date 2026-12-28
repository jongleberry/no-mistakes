import { Queue, Worker } from "bullmq";

const queue = new Queue("before-whole");
queue.add("send", {});
queue.add("invoice", {});
new Worker("before-whole", async (job) => {
  log(job);
  if (job.name === "send") return send(job.data);
});
