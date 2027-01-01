import { makeBroadcast, makeCache } from "./factories";
import { open } from "./unavailable";

export const events = makeBroadcast();
export const cache = makeCache();
export const pending = await open();
export default await makeBroadcast();

import { Broadcast } from "glide-mq";
function makeLocal() {
  return new Broadcast("orders");
}
const local = makeLocal();
export { local };

export let mutable = makeBroadcast();
export var legacy = makeBroadcast();
export const { nested } = makeStreams();
function makeStreams() {
  return { nested: new Broadcast("orders") };
}
