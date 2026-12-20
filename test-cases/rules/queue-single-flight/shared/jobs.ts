import { Queue, Worker } from "glide-mq";
import { sweep as clean } from "@fixture/maintenance";
import { sweep } from "@fixture/other";

const key = "shared";
export const queue = new Queue("maintenance");
queue.add("daily", {}, { ordering: { key, concurrency: 1 } });
queue.add("family", {}, { ordering: { key, concurrency: 1 } });
queue.add("other", {}, { ordering: { key: "other", concurrency: 1 } });

queue.add("shadow", {}, { ordering: { key: "shadow", concurrency: 1 } });
queue.add("dynamic", {}, { ordering: { key: "dynamic", concurrency: 1 }, ...options });
queue.add("parallel", {}, { ordering: { key: "parallel", concurrency: 2 } });
queue.add("computed", {}, { ordering: { key: "computed", concurrency: 1 }, [opt]: value });
queue.add("ordering-spread", {}, { ordering: { ...orderingOptions, key: "ordering-spread" } });
queue.add("unknown", {}, options);

new Worker("maintenance", async job => {
  switch (job.name) {
    case "daily": return clean();
  }
});

new Worker("maintenance", async job => {
  switch (job.name) {
    case "family": return clean();
    case "shadow": {
      const clean = async () => {};
      return clean();
    }
    case "parallel": return clean();
    case "computed": return clean();
    case "ordering-spread": return clean();
    case "dynamic": return clean();
    case "unknown": return clean();
    case "other": return sweep();
  }
});
