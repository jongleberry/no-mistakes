import { Queue } from "bullmq";
const queue = new Queue("bound");
queue.add("sync", {});
queue.add("import", {});
