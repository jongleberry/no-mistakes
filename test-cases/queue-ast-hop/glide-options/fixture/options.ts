import { Queue, Worker } from "glide-mq";
import { sweep } from "./maintenance";
const queue = new Queue("gem");
queue.addAndWait("ruby", {}, { ordering: { key: "red", concurrency: 1 } });
queue.addAndWait("jade", {}, { ordering: { key: "green", concurrency: 1 } });
new Worker("gem", async job => {
  switch (job.name) {
    case "ruby": return sweep();
    case "jade": return sweep();
    case "opal": return queue.addAndWait("opal", {}, { jobId: job.id });
  }
});
