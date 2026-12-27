import { Queue, Worker } from "bullmq";
import a from "./email";
import b from "./all-b";
const queue = new Queue("direct-ternary-fu");
queue.add("send-email", {});
queue.add("send-digest", {});
queue.add("send-invoice", {});
new Worker("direct-ternary-fu", process.env.X ? a : b);
