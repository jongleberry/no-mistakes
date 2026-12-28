import { Queue, Worker } from "bullmq";
import a from "./missing-a";
const queue = new Queue("direct-or-xi");
queue.add("send-email", {});
queue.add("send-digest", {});
queue.add("send-invoice", {});
new Worker(
  "direct-or-xi",
  a ||
    (async (job) => {
      if (job.name === "send-digest") return send(job.data);
    }),
);
