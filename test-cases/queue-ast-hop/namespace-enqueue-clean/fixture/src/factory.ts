import { send } from "@shop/jobs";
import { depot } from "./depot";
import * as shop from "./queues";
import * as queues from "./warehouse";

const safe = { attempts: 3, removeOnComplete: 100, removeOnFail: 100 };

export const direct = (id: string) => send(queues.parcels, "sent-direct", { id }, safe);
export const throughBarrel = (id: string) => send(shop.parcels, "sent-barrel", { id }, safe);
export const computed = (id: string) => send(queues["parcels"], "sent-computed", { id }, safe);
export const asserted = (id: string) => send(queues.parcels!, "sent-asserted", { id }, safe);
export const nested = (id: string) => send(depot.parcels, "sent-nested", { id }, safe);
export const defaulted = (id: string) => send(queues.default, "sent-defaulted", { id }, safe);

// The parameter or the local hides the import, so no options are needed.
type Cart = { parcels: { add(name: string, data: object): void } };
export const fill = (queues: Cart, id: string) => send(queues.parcels, "fill", { id });
export const fillComputed = (queues: Cart, id: string) => send(queues["parcels"], "fill", { id });
export const fillNested = (depot: Cart, id: string) => send(depot.parcels, "fill", { id });
export const stock = (cart: Cart, id: string) => {
  const queues = cart;
  return send(queues.parcels, "stock", { id });
};
