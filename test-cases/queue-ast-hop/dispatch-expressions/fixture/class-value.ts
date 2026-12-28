import { Queue, Worker } from "bullmq";
import { SEND } from "./names";

const queue = new Queue("class-value");
queue.add("send", {});
queue.add("invoice", {});
new Worker("class-value", async (job) => {
  if (job.name === SEND) return handle(job.data);
  const task = class {
    run() {
      save(job.data);
    }
  };
});
