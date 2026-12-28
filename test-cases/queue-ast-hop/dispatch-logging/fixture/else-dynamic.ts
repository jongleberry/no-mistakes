import { Queue, Worker } from "bullmq";

const queue = new Queue("else-dynamic");
queue.add("send", {});
queue.add("invoice", {});
new Worker("else-dynamic", async (job) => {
  if (job.name === "send") return send(job.data);
  else {
    deps[key].info(job.data);
  }
});
