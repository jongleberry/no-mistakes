import { send } from "@shop/jobs";
import { depot } from "./depot";
import * as shop from "./queues";
import * as queues from "./warehouse";

export const direct = (id: string) => send(queues.parcels, "sent-direct", { id });
export const throughBarrel = (id: string) => send(shop.parcels, "sent-barrel", { id });
export const computed = (id: string) => send(queues["parcels"], "sent-computed", { id });
export const templated = (id: string) => send(queues[`parcels`], "sent-templated", { id });
export const asserted = (id: string) => send(queues.parcels!, "sent-asserted", { id });
export const wrapped = (id: string) => send((queues satisfies object).parcels, "sent-wrapped", { id });
export const nested = (id: string) => send(depot.parcels, "sent-nested", { id });
export const defaulted = (id: string) => send(queues.default, "sent-defaulted", { id });
// The factory call above must not unlink a direct call on the same name.
export const again = (id: string) => queues.default.add("again", { id });
