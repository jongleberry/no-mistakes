import { Queue, Worker } from "bullmq";
import a from "./email";
import b from "./email";
const queue = new Queue("const-coalesce-ff");
queue.add("send-email", {});
queue.add("send-digest", {});
queue.add("send-invoice", {});
const pick = a ?? b;
new Worker("const-coalesce-ff", pick);
