import { Queue } from "bullmq";
const queue = new Queue("changed");
queue.add("sync", {});
queue.add("import", {});
