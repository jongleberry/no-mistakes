import { Queue, Worker } from "bullmq";
import a from "./email";
import b from "./missing-b";
const queue = new Queue("direct-ternary-fx");
queue.add("send-email", {});
queue.add("send-digest", {});
queue.add("send-invoice", {});
new Worker("direct-ternary-fx", process.env.X ? a : b);
