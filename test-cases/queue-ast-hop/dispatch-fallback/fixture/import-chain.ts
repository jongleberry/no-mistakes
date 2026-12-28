import { Queue, Worker } from "bullmq";
import { SEND, DIGEST } from "./names";

const queue = new Queue("import-chain");
queue.add("send-email", {});
queue.add("send-digest", {});
queue.add("send-invoice", {});
new Worker("import-chain", async (job) => {
  if (job.name === SEND) return send(job.data);
  else if (job.name === DIGEST) return digest(job.data);
});
