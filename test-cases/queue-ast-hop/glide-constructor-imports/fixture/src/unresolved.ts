import { BroadcastWorker, Broadcast, active } from "./cycle";
new BroadcastWorker("missing", async job => { if (job.name === "cycle") return true; });
new Broadcast("missing").publish("cycle", {});
active.publish("cycle", {});
