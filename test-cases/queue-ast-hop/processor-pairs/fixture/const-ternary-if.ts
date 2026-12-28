import { Queue, Worker } from "bullmq";
import b from "./email";
const queue = new Queue("const-ternary-if");
queue.add("send-email", {});
queue.add("send-digest", {});
queue.add("send-invoice", {});
const pick = process.env.X
  ? async (job) => {
      if (job.name === "send-digest") return send(job.data);
    }
  : b;
new Worker("const-ternary-if", pick);
