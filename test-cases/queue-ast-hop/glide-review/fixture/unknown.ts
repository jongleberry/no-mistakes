import { makeQueue } from "./factory";
const q = makeQueue();
q.addAndWait("waiting", {});
q.upsertJobScheduler("timer", {}, { name: "scheduled" });
