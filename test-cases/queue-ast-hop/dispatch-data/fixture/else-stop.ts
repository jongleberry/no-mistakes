import { Queue, Worker } from "bullmq";

const queue = new Queue("else-stop");
queue.add("send", {});
queue.add("invoice", {});
new Worker("else-stop", async (job) => {
  if (job.name === "send") return handle(job.data);
  else {
    return;
  }
});
