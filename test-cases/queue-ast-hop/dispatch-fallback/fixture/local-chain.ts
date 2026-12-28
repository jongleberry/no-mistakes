import { Queue, Worker } from "bullmq";
const LOCAL = "send-email";
const D = "send-digest";

const queue = new Queue("local-chain");
queue.add("send-email", {});
queue.add("send-digest", {});
queue.add("send-invoice", {});
new Worker("local-chain", async (job) => {
  if (job.name === LOCAL) return send(job.data);
  else if (job.name === D) return digest(job.data);
});
