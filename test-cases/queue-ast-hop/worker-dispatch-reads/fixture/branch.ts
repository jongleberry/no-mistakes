import { Worker } from "bullmq";

new Worker("q", (job) => {
  switch (job.name) {
    case "a":
      return job.name;
  }
});
