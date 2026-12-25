import { Worker } from "bullmq";

new Worker("orders", async (job) => {
  switch (job.name) {
    case "create":
      return job.data.id;
  }
});

new Worker("module-control", async (job) => {
  switch (job.name) {
    case "create":
      return job.data.id;
  }
});

new Worker("constructed", async (job) => job.data);
