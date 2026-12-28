import { Queue, Worker } from "bullmq";
import a from "./missing-a";
import b from "./email";
const queue = new Queue("const-ternary-xf");
queue.add("send-email", {});
queue.add("send-digest", {});
queue.add("send-invoice", {});
const pick = process.env.X ? a : b;
new Worker("const-ternary-xf", pick);
