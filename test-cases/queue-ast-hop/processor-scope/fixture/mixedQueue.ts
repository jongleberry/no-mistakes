import { Queue } from "bullmq";
const queue = new Queue("mixed");
queue.add("sync", {});
queue.add("import", {});
