import { Worker } from "bullmq";
import { orders } from "../producers/queues";

new Worker("invoices", async (job) => {
  switch (job.name) {
    case "bill":
      return orders.add("ship", job.data);
  }
});
