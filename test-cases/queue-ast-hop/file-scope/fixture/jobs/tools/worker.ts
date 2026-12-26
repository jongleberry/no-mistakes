import { Worker } from "bullmq";
import * as processors from "./processors.mts";

new Worker("orders", async (job) => {
  switch (job.name) {
    case "refund":
      return processors.refund();
    case "audit":
      return null;
  }
});
