import { Queue, Worker } from "bullmq";
import a from "./missing-a";
import b from "./missing-b";
const queue = new Queue("direct-coalesce-xx");
queue.add("send-email", {});
queue.add("send-digest", {});
queue.add("send-invoice", {});
new Worker("direct-coalesce-xx", a ?? b);
