import { Queue, Worker } from "bullmq";
import a from "./email";
import b from "./all-b";
const queue = new Queue("const-ternary-fu");
queue.add("send-email", {});
queue.add("send-digest", {});
queue.add("send-invoice", {});
const pick = process.env.X ? a : b;
new Worker("const-ternary-fu", pick);
