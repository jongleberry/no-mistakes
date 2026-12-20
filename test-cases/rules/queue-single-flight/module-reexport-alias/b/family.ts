import { Worker } from "glide-mq";
import { queue } from "../queue";
import { tidy } from "../shared/index";

queue.add("family", {}, { ordering: { key: "retention", concurrency: 1 } });

new Worker("maintenance", async job => {
  switch (job.name) {
    case "family": return tidy();
  }
});
