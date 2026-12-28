import { Queue, Worker } from "bullmq";
import a from "./missing-a";
const queue = new Queue("direct-ternary-xi");
queue.add("send-email", {});
queue.add("send-digest", {});
queue.add("send-invoice", {});
new Worker(
  "direct-ternary-xi",
  process.env.X
    ? a
    : async (job) => {
        if (job.name === "send-digest") return send(job.data);
      },
);
