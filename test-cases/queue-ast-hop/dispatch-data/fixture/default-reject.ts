import { Queue, Worker } from "bullmq";

const queue = new Queue("default-reject");
queue.add("send", {});
queue.add("invoice", {});
new Worker("default-reject", async (job) => {
  switch (job.name) {
    case "send":
      return handle(job.data);
    default: {
      throw new Error("unknown " + job.name);
    }
  }
});
