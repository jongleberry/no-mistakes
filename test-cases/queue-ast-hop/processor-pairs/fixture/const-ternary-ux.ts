import { Queue, Worker } from "bullmq";
import a from "./all-a";
import b from "./missing-b";
const queue = new Queue("const-ternary-ux");
queue.add("send-email", {});
queue.add("send-digest", {});
queue.add("send-invoice", {});
const pick = process.env.X ? a : b;
new Worker("const-ternary-ux", pick);
