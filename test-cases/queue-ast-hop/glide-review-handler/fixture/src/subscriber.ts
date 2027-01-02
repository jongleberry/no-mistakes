import { BroadcastWorker } from "glide-mq";

new BroadcastWorker("events", async (job) => {
  switch (job.name) {
    case "billing.paid":
    case "orders.new":
      return job.data;
  }
}, { subjects: ["orders.*"] });
