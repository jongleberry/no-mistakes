import { limits } from "./limits";

// #8513: Wildcard (*) receiver with zero matching path segments stays quiet.
export const read = (region: string, kind: string) => limits[region][kind];
export const single = (obj: Record<string, unknown>, key: string) => obj[key];
export const destructureNone = (a: string, b: string) => {
  const { [a]: { [b]: val } } = limits;
  return val;
};

// Wildcard (*) receiver with exact match still reports.
export const send = (client: any) => client.responses.create({});

// Wildcard (*) receiver with at least one known matching segment reports unanalyzable.
export const partialFirst = (client: any, method: string) => client["responses"][method];
export const partialSecond = (client: any, service: string) => client[service].create;
export const destructurePartial = (client: any, method: string) => {
  const { [method]: fn } = client.responses;
  return fn;
};

// Named receiver keeps existing uncertain behavior even when zero path segments match.
declare const k: string;
declare const a: string;
declare const b: string;
records[k];
caches[a][b];

// Middle wildcard (*) does NOT count as a known named match (#8513 + #8514).
declare const env: any;
env[a].users[b];
env.stores[a][b];
env[a].users.clear;

// Only the conservative items.remove chain reports uncertain keys.
declare const registry: any;
declare function factory(): any;
registry.items[k];
registry[k].add;
const { [k]: dynamicItem } = registry.items;
factory().items.add();
registry[k].items["add"]();
const { add: addItem } = registry.items;

// A middle wildcard accepts any key, but the named suffix must match.
registry.groups[k][a] = b;
registry.groups[k].save = b;
