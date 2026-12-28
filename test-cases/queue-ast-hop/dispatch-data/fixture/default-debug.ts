import { Queue, Worker } from "bullmq";

const queue = new Queue("default-debug");
queue.add("send", {});
queue.add("invoice", {});
new Worker("default-debug", async (job) => {
  switch (job.name) {
    case "send":
      return handle(job.data);
    default: {
      if (debug) log("x");
      return save(job.data);
    }
  }
});
