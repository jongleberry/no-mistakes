import { Queue } from "bullmq";
const queue = new Queue("inline");
queue.add("sync", {});
queue.add("import", {});
