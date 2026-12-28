import { Queue, Worker } from "bullmq";
import { SEND } from "./names";

const queue = new Queue("logical-assign");
queue.add("send", {});
queue.add("invoice", {});
new Worker("logical-assign", async (job) => {
  if (job.name === SEND) return handle(job.data);
  result ||= save(job.data);
});
