import { Queue, Worker } from "bullmq";
import a from "./email";
import b from "./missing-b";
const queue = new Queue("const-coalesce-fx");
queue.add("send-email", {});
queue.add("send-digest", {});
queue.add("send-invoice", {});
const pick = a ?? b;
new Worker("const-coalesce-fx", pick);
