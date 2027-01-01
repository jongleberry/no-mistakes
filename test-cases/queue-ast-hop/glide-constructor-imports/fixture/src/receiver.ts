import stream from "./default";
import { BroadcastWorker } from "glide-mq";
stream.publish("defaulted", {});
new BroadcastWorker("default", async job => {
  if (job.name === "defaulted") return true;
});
