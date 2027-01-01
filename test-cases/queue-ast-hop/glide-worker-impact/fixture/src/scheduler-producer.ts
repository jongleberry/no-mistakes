import { alpha } from "./queues";
export const enqueue = () => alpha.upsertJobScheduler("tick", {}, { name: "scheduled" });
