import { Queue } from "bullmq";
const queue = new Queue("declared");
queue.add("sync", {});
queue.add("import", {});
