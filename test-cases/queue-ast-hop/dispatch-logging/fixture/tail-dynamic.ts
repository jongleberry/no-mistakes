import { Queue, Worker } from "bullmq";

const queue = new Queue("tail-dynamic");
queue.add("send", {});
queue.add("invoice", {});
new Worker("tail-dynamic", async (job) => {
  if (job.name === "send") return send(job.data);
  deps[key].info(job.data);
});
