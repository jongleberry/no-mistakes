import { Queue, Worker } from "bullmq";

const queue = new Queue("before-dynamic");
queue.add("send", {});
queue.add("invoice", {});
new Worker("before-dynamic", async (job) => {
  deps[key].info(job.data);
  if (job.name === "send") return send(job.data);
});
