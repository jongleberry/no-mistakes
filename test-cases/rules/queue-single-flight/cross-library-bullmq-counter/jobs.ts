import { Worker } from "bullmq";
import { bullQueue } from "./a-bull";
import { sweep } from "./maintenance";

bullQueue.add("daily", {}, { ordering: { key: "cleanup", concurrency: 1 } });
bullQueue.add("family", {}, { ordering: { key: "retention", concurrency: 1 } });

new Worker("maintenance", async job => {
  switch (job.name) {
    case "daily": return sweep();
    case "family": return sweep();
  }
});
