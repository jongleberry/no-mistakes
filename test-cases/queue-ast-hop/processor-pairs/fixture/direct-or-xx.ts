import { Queue, Worker } from "bullmq";
import a from "./missing-a";
import b from "./missing-b";
const queue = new Queue("direct-or-xx");
queue.add("send-email", {});
queue.add("send-digest", {});
queue.add("send-invoice", {});
new Worker("direct-or-xx", a || b);
