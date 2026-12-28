import { Queue, Worker } from "bullmq";
import a from "./missing-a";
import b from "./email";
const queue = new Queue("const-or-xf");
queue.add("send-email", {});
queue.add("send-digest", {});
queue.add("send-invoice", {});
const pick = a || b;
new Worker("const-or-xf", pick);
