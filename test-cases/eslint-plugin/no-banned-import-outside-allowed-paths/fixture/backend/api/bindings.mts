import { client as cache, other } from "@stores/cache";
import { client } from "@stores/other";
cache.get("key");
cache();
other.get("key");
client.get("key");
export function read(cache) {
  return cache.get("key");
}
