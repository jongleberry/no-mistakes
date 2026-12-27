import { Queue, Worker } from "bullmq";
import a from "./missing-a";
import b from "./all-b";
const queue = new Queue("direct-coalesce-xu");
queue.add("send-email", {});
queue.add("send-digest", {});
queue.add("send-invoice", {});
new Worker("direct-coalesce-xu", a ?? b);
