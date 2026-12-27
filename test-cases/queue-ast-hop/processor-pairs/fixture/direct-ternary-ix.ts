import { Queue, Worker } from "bullmq";
import b from "./missing-b";
const queue = new Queue("direct-ternary-ix");
queue.add("send-email", {});
queue.add("send-digest", {});
queue.add("send-invoice", {});
new Worker(
  "direct-ternary-ix",
  process.env.X
    ? async (job) => {
        if (job.name === "send-digest") return send(job.data);
      }
    : b,
);
