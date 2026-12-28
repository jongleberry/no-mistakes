import { Queue, Worker } from "bullmq";
import { SEND, DIGEST } from "./names";

const queue = new Queue("import-else-throw");
queue.add("send-email", {});
queue.add("send-digest", {});
queue.add("send-invoice", {});
new Worker("import-else-throw", async (job) => {
  if (job.name === SEND) return send(job.data);
  else if (job.name === DIGEST) return digest(job.data);
  else throw new Error("unexpected");
});
