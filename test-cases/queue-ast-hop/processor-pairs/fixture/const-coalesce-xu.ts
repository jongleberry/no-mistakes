import { Queue, Worker } from "bullmq";
import a from "./missing-a";
import b from "./all-b";
const queue = new Queue("const-coalesce-xu");
queue.add("send-email", {});
queue.add("send-digest", {});
queue.add("send-invoice", {});
const pick = a ?? b;
new Worker("const-coalesce-xu", pick);
