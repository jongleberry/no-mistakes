import { Queue } from "bullmq";
const queue = new Queue("callback");
queue.add("sync", {});
queue.add("import", {});
