import { Queue, Worker } from "bullmq";
import a from "./all-a";
import b from "./missing-b";
const queue = new Queue("direct-or-ux");
queue.add("send-email", {});
queue.add("send-digest", {});
queue.add("send-invoice", {});
new Worker("direct-or-ux", a || b);
