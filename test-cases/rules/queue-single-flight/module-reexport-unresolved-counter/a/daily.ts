import { Worker } from "glide-mq";
import { queue } from "../queue";
import { sweep } from "../shared/maintenance";
import { log } from "../shared/helper";

queue.add("daily", {}, { ordering: { key: "cleanup", concurrency: 1 } });

new Worker("maintenance", async job => {
  switch (job.name) {
    case "daily":
      log();
      return sweep();
  }
});
