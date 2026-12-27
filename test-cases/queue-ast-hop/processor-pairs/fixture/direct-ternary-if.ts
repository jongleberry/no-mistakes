import { Queue, Worker } from "bullmq";
import b from "./email";
const queue = new Queue("direct-ternary-if");
queue.add("send-email", {});
queue.add("send-digest", {});
queue.add("send-invoice", {});
new Worker(
  "direct-ternary-if",
  process.env.X
    ? async (job) => {
        if (job.name === "send-digest") return send(job.data);
      }
    : b,
);
