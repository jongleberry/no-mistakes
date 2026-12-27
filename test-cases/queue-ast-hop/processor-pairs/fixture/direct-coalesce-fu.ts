import { Queue, Worker } from "bullmq";
import a from "./email";
import b from "./all-b";
const queue = new Queue("direct-coalesce-fu");
queue.add("send-email", {});
queue.add("send-digest", {});
queue.add("send-invoice", {});
new Worker("direct-coalesce-fu", a ?? b);
