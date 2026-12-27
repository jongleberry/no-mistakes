import { Queue, Worker } from "bullmq";
import a from "./all-a";
import b from "./email";
const queue = new Queue("const-ternary-uf");
queue.add("send-email", {});
queue.add("send-digest", {});
queue.add("send-invoice", {});
const pick = process.env.X ? a : b;
new Worker("const-ternary-uf", pick);
