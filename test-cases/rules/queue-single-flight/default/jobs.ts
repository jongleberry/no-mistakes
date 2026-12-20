import { Queue, Worker } from "glide-mq";
import { sweep as clean } from "@fixture/maintenance";

export const queue = new Queue("maintenance");
queue.add("daily", {}, { ordering: { key: "cleanup", concurrency: 1 } });
queue.add("family", {}, { ordering: { key: "retention", concurrency: 1 } });

new Worker("maintenance", async job => {
  switch (job.name) {
    case "daily":
      job.log("skip");
      break;
    default: return clean();
  }
});

new Worker("maintenance", async job => {
  switch (job.name) {
    case "family": return clean();
  }
});

new Worker("maintenance", async job => {
  if (job.name === "daily") return;
  return clean();
});

new Worker("maintenance", async job => {
  switch (job.name) {
    case "daily": {
      if (job.data.skip) return;
      else break;
    }
    default: return clean();
  }
});

new Worker("maintenance", async job => {
  switch (job.name) {
    case "daily":
      try { return await other(); } catch (e) { throw e; }
    case "family": return clean();
  }
});

new Worker("maintenance", async job => {
  switch (job.name) {
    case "daily":
      dispatch: switch (job.data.kind) {
        case "a":
        case "b": return other();
        default: throw new Error();
      }
    case "family": return clean();
  }
});

new Worker("maintenance", async job => {
  switch (job.name) {
    case "daily":
      try { await other(); } finally { return; }
    case "family": return clean();
  }
});
