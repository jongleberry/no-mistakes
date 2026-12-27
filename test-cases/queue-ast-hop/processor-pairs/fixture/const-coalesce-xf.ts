import { Queue, Worker } from "bullmq";
import a from "./missing-a";
import b from "./email";
const queue = new Queue("const-coalesce-xf");
queue.add("send-email", {});
queue.add("send-digest", {});
queue.add("send-invoice", {});
const pick = a ?? b;
new Worker("const-coalesce-xf", pick);
