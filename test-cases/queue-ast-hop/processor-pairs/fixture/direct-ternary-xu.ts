import { Queue, Worker } from "bullmq";
import a from "./missing-a";
import b from "./all-b";
const queue = new Queue("direct-ternary-xu");
queue.add("send-email", {});
queue.add("send-digest", {});
queue.add("send-invoice", {});
new Worker("direct-ternary-xu", process.env.X ? a : b);
