import { makeQueue } from "./factory";
makeQueue().add("send", {}, { deduplication: { mode: "debounce", ttl: 10 } });
function shadowed(makeQueue: () => Set<string>) {
  makeQueue().add("send");
}
