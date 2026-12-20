import { Worker } from "glide-mq";
import { queue } from "../queue";
import { sweep } from "../shared/maintenance";

queue.add("daily", {}, { ordering: { key: "cleanup", concurrency: 1 } });

new Worker("maintenance", async job => {
  switch (job.name) {
    case "daily": return sweep();
  }
});
