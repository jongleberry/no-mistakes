import { Queue, Worker } from "bullmq";

const queue = new Queue("common-reject");
queue.add("send", {});
queue.add("invoice", {});
new Worker("common-reject", async (job) => {
  if (job.name === "send") return handle(job.data);
  throw new Error("unknown " + job.name);
});
