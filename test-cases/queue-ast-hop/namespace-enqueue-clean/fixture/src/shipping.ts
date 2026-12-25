import * as events from "@shop/events";
import * as db from "./db";
import * as queues from "./warehouse";

export const direct = (id: string) =>
  queues.parcels.add("direct", { id }, { attempts: 3, removeOnComplete: 100, removeOnFail: 100 });
export const computed = (id: string) =>
  queues["parcels"].add("computed", { id }, { attempts: 3, removeOnComplete: 100, removeOnFail: 100 });

// Not queues: a table, a set beside the queue, and a package.
export const save = (id: string) => db.parcels.add("save", { id });
export const saveComputed = (id: string) => db["parcels"].add("save", { id });
export const note = (id: string) => queues.seen.add(id);
export const emit = (id: string) => events.parcels.add("emit", { id });

// The parameter hides the import.
type Cart = { parcels: { add(name: string, data: object): void } };
export const fill = (queues: Cart, id: string) => queues.parcels.add("fill", { id });
export const fillComputed = (queues: Cart, id: string) => queues["parcels"].add("fill", { id });
