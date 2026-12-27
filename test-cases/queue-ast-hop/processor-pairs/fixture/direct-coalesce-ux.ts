import { Queue, Worker } from "bullmq";
import a from "./all-a";
import b from "./missing-b";
const queue = new Queue("direct-coalesce-ux");
queue.add("send-email", {});
queue.add("send-digest", {});
queue.add("send-invoice", {});
new Worker("direct-coalesce-ux", a ?? b);
