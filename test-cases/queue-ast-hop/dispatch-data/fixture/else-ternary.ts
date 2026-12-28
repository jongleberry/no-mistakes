import { Queue, Worker } from "bullmq";

const queue = new Queue("else-ternary");
queue.add("send", {});
queue.add("invoice", {});
new Worker("else-ternary", async (job) => {
  if (job.name === "send") return handle(job.data);
  else {
    return enabled ? save(job.data) : undefined;
  }
});
