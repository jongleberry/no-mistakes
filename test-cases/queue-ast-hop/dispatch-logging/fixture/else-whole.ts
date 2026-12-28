import { Queue, Worker } from "bullmq";

const queue = new Queue("else-whole");
queue.add("send", {});
queue.add("invoice", {});
new Worker("else-whole", async (job) => {
  if (job.name === "send") return send(job.data);
  else {
    log(job);
  }
});
