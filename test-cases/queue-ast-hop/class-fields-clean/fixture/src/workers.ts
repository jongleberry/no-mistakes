import { Worker } from "bullmq";

new Worker("orders", async (job) => {
  switch (job.name) {
    case "create":
      return job.data.id;
  }
});
