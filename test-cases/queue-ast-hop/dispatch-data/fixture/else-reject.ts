import { Queue, Worker } from "bullmq";

const queue = new Queue("else-reject");
queue.add("send", {});
queue.add("invoice", {});
new Worker("else-reject", async (job) => {
  if (job.name === "send") return handle(job.data);
  else {
    throw new Error("unknown " + job.name);
  }
});
