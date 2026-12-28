import { Queue, Worker } from "bullmq";

const queue = new Queue("common-stop");
queue.add("send", {});
queue.add("invoice", {});
new Worker("common-stop", async (job) => {
  if (job.name === "send") return handle(job.data);
  return;
});
