import { Queue, Worker } from "bullmq";
import a from "./all-a";
import b from "./missing-b";
const queue = new Queue("const-coalesce-ux");
queue.add("send-email", {});
queue.add("send-digest", {});
queue.add("send-invoice", {});
const pick = a ?? b;
new Worker("const-coalesce-ux", pick);
