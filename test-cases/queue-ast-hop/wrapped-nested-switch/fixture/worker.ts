import { Worker } from "bullmq";
import { withLogging } from "logging";

new Worker("q", withLogging(withLogging(async (job) => {
  switch (job.name) {
    case "send-email":
      return send(job.data);
  }
})));
