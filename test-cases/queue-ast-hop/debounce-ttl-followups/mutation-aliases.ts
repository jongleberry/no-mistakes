declare const queue: { add(name: string, data: object, options: object): void };

const original = { deduplication: { id: "a", mode: "debounce", ttl: 1000 } };
const a1 = original;
const a2 = a1;
const a3 = a2;
const a4 = a3;
const a5 = a4;
const a6 = a5;
const a7 = a6;
const a8 = a7;
const a9 = a8;
const a10 = a9;
const a11 = a10;
const a12 = a11;
const a13 = a12;
const a14 = a13;
const a15 = a14;
const a16 = a15;
const a17 = a16;
a17.deduplication.mode = "simple";
a17.deduplication.ttl++;
queue.add("long-chain", {}, original);

const options = { deduplication: { id: "b", mode: "debounce", ttl: 1000 } };
const dedup = options.deduplication;
dedup.mode = "simple";
queue.add("nested-property", {}, options);

const shared = { deduplication: { id: "c", mode: "debounce", ttl: 1000 } };
const untouched = { deduplication: { id: "d", mode: "debounce", ttl: 1000 } };
namespace Jobs {
  export const alias = shared;
  export const shadowed = untouched;
}
namespace Jobs {
  const shared = { deduplication: { mode: "simple" } };
  const shadowed = shared;
  shadowed.deduplication.mode = "debounce";
  alias.deduplication.mode = "simple";
}
queue.add("merged-export", {}, shared);
queue.add("shadowed-export", {}, untouched);
