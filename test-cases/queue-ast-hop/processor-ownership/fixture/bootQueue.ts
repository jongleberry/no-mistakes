import { Queue } from "bullmq";
const queue = new Queue("boot");
queue.add("sync", {});
queue.add("import", {});
