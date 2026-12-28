import { Queue, Worker } from "bullmq";

const queue = new Queue("default-stop");
queue.add("send", {});
queue.add("invoice", {});
new Worker("default-stop", async (job) => {
  switch (job.name) {
    case "send":
      return handle(job.data);
    default: {
      return;
    }
  }
});
