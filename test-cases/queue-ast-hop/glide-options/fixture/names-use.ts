import { Queue, Worker } from "glide-mq";
import { QUARTZ } from "./names";
const LOCAL = "quartz";
const queue = new Queue("mineral");
queue.add("quartz", {});
queue.add(LOCAL, {});
queue.add(QUARTZ, {});
queue.addAndWait("quartz", {});
queue.addAndWait(LOCAL, {});
queue.addAndWait(QUARTZ, {});
queue.upsertJobScheduler("a", {}, { name: "quartz" });
queue.upsertJobScheduler("b", {}, { name: LOCAL });
queue.upsertJobScheduler("c", {}, { name: QUARTZ });
new Worker("mineral", async job => {
  if (job.name === "quartz") return 1;
});
