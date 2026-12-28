import { Queue, Worker } from "bullmq";
import a from "./missing-a";
import b from "./email";
const queue = new Queue("direct-ternary-xf");
queue.add("send-email", {});
queue.add("send-digest", {});
queue.add("send-invoice", {});
new Worker("direct-ternary-xf", process.env.X ? a : b);
