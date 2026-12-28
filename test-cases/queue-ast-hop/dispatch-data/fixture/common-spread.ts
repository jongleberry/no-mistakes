import { Queue, Worker } from "bullmq";

const queue = new Queue("common-spread");
queue.add("send", {});
queue.add("invoice", {});
new Worker("common-spread", async (job) => {
  if (job.name === "send") return handle(job.data);
  return save({ ...job.data });
});
