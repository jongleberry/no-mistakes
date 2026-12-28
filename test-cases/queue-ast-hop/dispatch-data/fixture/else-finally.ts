import { Queue, Worker } from "bullmq";

const queue = new Queue("else-finally");
queue.add("send", {});
queue.add("invoice", {});
new Worker("else-finally", async (job) => {
  if (job.name === "send") return handle(job.data);
  else {
    try {
      log("start");
    } finally {
      await save(job["data"]);
    }
  }
});
