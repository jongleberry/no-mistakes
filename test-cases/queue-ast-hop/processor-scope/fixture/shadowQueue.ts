import { Queue } from "bullmq";
const queue = new Queue("shadow");
queue.add("sync", {});
queue.add("import", {});
