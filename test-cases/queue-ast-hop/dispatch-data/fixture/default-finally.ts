import { Queue, Worker } from "bullmq";

const queue = new Queue("default-finally");
queue.add("send", {});
queue.add("invoice", {});
new Worker("default-finally", async (job) => {
  switch (job.name) {
    case "send":
      return handle(job.data);
    default: {
      try {
        log("start");
      } finally {
        await save(job["data"]);
      }
    }
  }
});
