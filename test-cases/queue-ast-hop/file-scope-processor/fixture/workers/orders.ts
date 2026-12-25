import { Worker } from "bullmq";
import { invoices, orders } from "../producers/queues";

new Worker("orders", async (job) => {
  switch (job.name) {
    case "ship":
      await orders.add("ship", job.data, { deduplication: { id: job.deduplicationId } });
      return invoices.add("bill", job.data);
  }
});
