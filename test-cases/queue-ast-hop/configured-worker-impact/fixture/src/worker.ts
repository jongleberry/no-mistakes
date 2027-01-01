import { Worker } from "glide-mq";
import * as processors from "./processors.mts";

new Worker("orders", async (job) => {
  switch (job.name) {
    case "ship":
      return processors.ship();
    case "restock":
      return null;
  }
});
