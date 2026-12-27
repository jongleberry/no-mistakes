import { Queue, Worker } from "bullmq";
const queue = new Queue("const-ternary-ii");
queue.add("send-email", {});
queue.add("send-digest", {});
queue.add("send-invoice", {});
const pick = process.env.X
  ? async (job) => {
      if (job.name === "send-digest") return send(job.data);
    }
  : async (job) => {
      if (job.name === "send-digest") return send(job.data);
    };
new Worker("const-ternary-ii", pick);
