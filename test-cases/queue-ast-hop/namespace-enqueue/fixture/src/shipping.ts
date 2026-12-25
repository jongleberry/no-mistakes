import * as shop from "./queues";
import * as queues from "./warehouse";

export const direct = (id: string) => queues.parcels.add("direct", { id });
export const throughBarrel = (id: string) => shop.parcels.add("barrel", { id });
export const bulk = (id: string) => queues.parcels.addBulk([{ name: "bulk", data: { id } }]);
export const computed = (id: string) => queues["parcels"].add("computed", { id });
export const optional = (id: string) => queues.parcels?.add("optional", { id });
export const asserted = (id: string) => queues.parcels!.add("asserted", { id });
export const defaulted = (id: string) => queues.default.add("defaulted", { id });
export const scheduled = () =>
  queues.parcels.upsertJobScheduler("nightly", { every: 86_400_000 }, { name: "scheduled" });
