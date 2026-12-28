import { Queue } from "bullmq";
const queue = new Queue("config");
queue.add("sync", {});
queue.add("import", {});
