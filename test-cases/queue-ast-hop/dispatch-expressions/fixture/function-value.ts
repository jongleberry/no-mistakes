import { Queue, Worker } from "bullmq";
import { SEND } from "./names";

const queue = new Queue("function-value");
queue.add("send", {});
queue.add("invoice", {});
new Worker("function-value", async (job) => {
  if (job.name === SEND) return handle(job.data);
  const later = function () {
    save(job.data);
  };
});
