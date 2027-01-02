import { BroadcastWorker } from "glide-mq";

declare const subjectFilters: string[];

new BroadcastWorker("events", async (job) => job.data, {
  subscription: "unreadable",
  subjects: subjectFilters,
});
