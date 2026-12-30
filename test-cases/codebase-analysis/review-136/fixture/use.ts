import * as queues from "./warehouse";
import * as shop from "./shop"; // export * as warehouse from "./warehouse";
export const dynamic = (name: "parcels") => queues[name].add("ship", {});
export const nested = () => shop.warehouse.parcels.add("ship", {});
export const passed = (all: typeof queues) => all.parcels.add("ship", {});
export class Shipping {
  private readonly queues = queues;
  ship() {
    return this.queues.parcels.add("ship", {});
  }
}
export const lazily = async () => {
  const lazy = await import("./warehouse");
  return lazy.parcels.add("ship", {});
};
const alias = queues;
export const aliased = () => alias.parcels.add("ship", {});
export const ordinary = { parcels: new Set<string>() }; ordinary.parcels.add("ship");
export const shadow = (queues: { parcels: Set<string> }) => queues.parcels.add("ship");
