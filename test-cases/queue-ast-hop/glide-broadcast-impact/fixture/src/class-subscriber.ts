import { BroadcastWorker } from "glide-mq";

class OrdersSubscriber extends BroadcastWorker {
  constructor() {
    super("events", async (job) => job.data, {
      subscription: "class-filtered",
      subjects: ["orders.*"],
    });
  }
}

new OrdersSubscriber();
