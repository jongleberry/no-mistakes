import { Queue, Worker } from "bullmq";
import a from "./all-a";
import b from "./email";
const queue = new Queue("direct-ternary-uf");
queue.add("send-email", {});
queue.add("send-digest", {});
queue.add("send-invoice", {});
new Worker("direct-ternary-uf", process.env.X ? a : b);
