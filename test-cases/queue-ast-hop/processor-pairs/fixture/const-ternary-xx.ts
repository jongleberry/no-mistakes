import { Queue, Worker } from "bullmq";
import a from "./missing-a";
import b from "./missing-b";
const queue = new Queue("const-ternary-xx");
queue.add("send-email", {});
queue.add("send-digest", {});
queue.add("send-invoice", {});
const pick = process.env.X ? a : b;
new Worker("const-ternary-xx", pick);
