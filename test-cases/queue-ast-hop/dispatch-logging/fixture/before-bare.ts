import { Queue, Worker } from "bullmq";

const queue = new Queue("before-bare");
queue.add("send", {});
queue.add("invoice", {});
new Worker("before-bare", async (job) => {
  log("skip");
  if (job.name === "send") return send(job.data);
});
