import { Queue, Worker } from "bullmq";
import { CAST } from "./names";

const queue = new Queue("cast-if");
queue.add("send-email", {});
queue.add("send-digest", {});
queue.add("send-invoice", {});
new Worker("cast-if", async (job) => {
  if (job.name === CAST) return send(job.data);
});
