import { Queue, Worker } from "bullmq";
import a from "./email";
import b from "./email";
const queue = new Queue("direct-coalesce-ff");
queue.add("send-email", {});
queue.add("send-digest", {});
queue.add("send-invoice", {});
new Worker("direct-coalesce-ff", a ?? b);
