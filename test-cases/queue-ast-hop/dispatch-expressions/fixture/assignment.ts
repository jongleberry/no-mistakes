import { Queue, Worker } from "bullmq";
import { SEND } from "./names";

const queue = new Queue("assignment");
queue.add("send", {});
queue.add("invoice", {});
new Worker("assignment", async (job) => {
  if (job.name === SEND) return handle(job.data);
  result = enabled && save(job.data);
});
