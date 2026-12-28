import { Queue, Worker } from "bullmq";

const queue = new Queue("else-bare");
queue.add("send", {});
queue.add("invoice", {});
new Worker("else-bare", async (job) => {
  if (job.name === "send") return send(job.data);
  else {
    log("skip");
  }
});
