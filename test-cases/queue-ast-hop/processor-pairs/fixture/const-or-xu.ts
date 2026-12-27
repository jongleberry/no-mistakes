import { Queue, Worker } from "bullmq";
import a from "./missing-a";
import b from "./all-b";
const queue = new Queue("const-or-xu");
queue.add("send-email", {});
queue.add("send-digest", {});
queue.add("send-invoice", {});
const pick = a || b;
new Worker("const-or-xu", pick);
