import { Queue, Worker } from "bullmq";
import a from "./all-a";
const queue = new Queue("direct-ternary-ui");
queue.add("send-email", {});
queue.add("send-digest", {});
queue.add("send-invoice", {});
new Worker(
  "direct-ternary-ui",
  process.env.X
    ? a
    : async (job) => {
        if (job.name === "send-digest") return send(job.data);
      },
);
