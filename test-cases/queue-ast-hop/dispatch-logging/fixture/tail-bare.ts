import { Queue, Worker } from "bullmq";

const queue = new Queue("tail-bare");
queue.add("send", {});
queue.add("invoice", {});
new Worker("tail-bare", async (job) => {
  if (job.name === "send") return send(job.data);
  log("skip");
});
