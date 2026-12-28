import { Queue, Worker } from "bullmq";

const queue = new Queue("before-factory");
queue.add("send", {});
queue.add("invoice", {});
new Worker("before-factory", async (job) => {
  getSink().debug(job.data);
  if (job.name === "send") return send(job.data);
});
