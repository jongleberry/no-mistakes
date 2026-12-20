import { Worker } from "glide-mq";
import { queue } from "../queue";
import { sweep } from "../shared/maintenance";

queue.add("family", {}, { ordering: { key: "cleanup", concurrency: 1 } });

new Worker("maintenance", async job => {
  switch (job.name) {
    case "family": return sweep();
  }
});
