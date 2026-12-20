import { Worker } from "glide-mq";
import { queue } from "./z-factory";
import { sweep } from "./maintenance";

queue.add("daily", {}, { ordering: { key: "cleanup", concurrency: 1 } });
queue.add("family", {}, { ordering: { key: "retention", concurrency: 1 } });

new Worker("maintenance", async job => {
  switch (job.name) {
    case "daily": return sweep();
    case "family": return sweep();
  }
});
