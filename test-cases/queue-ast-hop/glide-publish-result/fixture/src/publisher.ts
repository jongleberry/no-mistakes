import { getBroadcast as get, makeBroadcast, cache } from "./factories";

get().publish("created", {});
const stream = makeBroadcast();
stream.publish("paid", {});
cache().publish("created", {});
const redis = cache();
redis.publish(channel, {});
