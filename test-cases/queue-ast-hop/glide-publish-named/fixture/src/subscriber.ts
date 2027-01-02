import { BroadcastWorker } from "glide-mq";

new BroadcastWorker("orders", async (job) => {
  switch (job.name) {
    case "created":
      return job.data;
  }
}, { subjects: filters });

new BroadcastWorker("orders", async (job) => {
  switch (job.name) {
    case "paid":
      return job.data;
  }
}, { subjects: ["paid"] });

new BroadcastWorker("elsewhere", async (job) => {
  switch (job.name) {
    case "deleted":
      return job.data;
  }
}, { subjects: filters });
