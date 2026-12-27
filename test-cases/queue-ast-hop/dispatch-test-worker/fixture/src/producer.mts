import { Queue } from "bullmq";

const queue = new Queue("mail");
queue.add("send", {});
queue.add("invoice", {});
