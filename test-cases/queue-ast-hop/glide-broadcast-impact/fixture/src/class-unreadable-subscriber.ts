import { BroadcastWorker } from "glide-mq";

class UnreadableSubscriber extends BroadcastWorker {
  constructor(subjects: string[]) {
    super("events", async (job) => job.data, {
      subscription: "class-unreadable",
      subjects,
    });
  }
}

declare const filters: string[];
new UnreadableSubscriber(filters);
