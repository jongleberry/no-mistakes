import { Queue, Worker } from "glide-mq";
import { sweep } from "@fixture/maintenance";

export const queue = new Queue("maintenance");
let key = "first";
key = "shared";
queue.add("daily", {}, { ordering: { key, concurrency: 1 } });
queue.add("family", {}, { ordering: { key: "shared", concurrency: 1 } });

var redeclared = "first";
var redeclared = "shared";
queue.add("nightly", {}, { ordering: { key: redeclared, concurrency: 1 } });

new Worker("maintenance", async job => {
  switch (job.name) {
    case "daily": return sweep();
    case "family": return sweep();
    case "nightly": return sweep();
  }
});
