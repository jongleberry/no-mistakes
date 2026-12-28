import { Queue, Worker } from "bullmq";
import a from "./all-a";
import b from "./email";
const queue = new Queue("const-coalesce-uf");
queue.add("send-email", {});
queue.add("send-digest", {});
queue.add("send-invoice", {});
const pick = a ?? b;
new Worker("const-coalesce-uf", pick);
