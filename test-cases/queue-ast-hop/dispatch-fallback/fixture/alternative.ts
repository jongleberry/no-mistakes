import { Queue, Worker } from "bullmq";
import process from "./handler";

const queue = new Queue("alternative");
queue.add("send-email", {});
queue.add("invoice", {});
new Worker(
  "alternative",
  enabled
    ? process
    : (job) => {
        if (job.name === "send-email") return send(job.data);
      },
);
