import { Queue } from "bullmq";
const queue = new Queue("alias");
queue.add("sync", {});
queue.add("import", {});
