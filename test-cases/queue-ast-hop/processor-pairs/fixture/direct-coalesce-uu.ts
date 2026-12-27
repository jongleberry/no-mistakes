import { Queue, Worker } from "bullmq";
import a from "./all-a";
import b from "./all-b";
const queue = new Queue("direct-coalesce-uu");
queue.add("send-email", {});
queue.add("send-digest", {});
queue.add("send-invoice", {});
new Worker("direct-coalesce-uu", a ?? b);
