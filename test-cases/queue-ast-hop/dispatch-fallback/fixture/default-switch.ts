import { Queue, Worker } from "bullmq";
import DEFAULT from "./default";

const queue = new Queue("default-switch");
queue.add("send-email", {});
queue.add("send-digest", {});
queue.add("send-invoice", {});
new Worker("default-switch", async (job) => {
  switch (job.name) {
    case DEFAULT:
      return send(job.data);
  }
});
