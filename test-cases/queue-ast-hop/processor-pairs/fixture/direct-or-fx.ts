import { Queue, Worker } from "bullmq";
import a from "./email";
import b from "./missing-b";
const queue = new Queue("direct-or-fx");
queue.add("send-email", {});
queue.add("send-digest", {});
queue.add("send-invoice", {});
new Worker("direct-or-fx", a || b);
