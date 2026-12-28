import { Queue, Worker } from "bullmq";

const queue = new Queue("common-finally");
queue.add("send", {});
queue.add("invoice", {});
new Worker("common-finally", async (job) => {
  if (job.name === "send") return handle(job.data);
  try {
    log("start");
  } finally {
    await save(job["data"]);
  }
});
