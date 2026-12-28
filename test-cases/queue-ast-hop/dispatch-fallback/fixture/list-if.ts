import { Queue, Worker } from "bullmq";
import { ALIAS } from "./names";

const queue = new Queue("list-if");
queue.add("send-email", {});
queue.add("send-digest", {});
queue.add("send-invoice", {});
new Worker("list-if", async (job) => {
  if (job.name === ALIAS) return send(job.data);
});
