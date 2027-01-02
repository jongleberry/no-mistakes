import { cache, queue } from "./client";
import { events } from "./missing";
import bus from "pubsub";

cache.publish("cache", {});
queue.publish("queue", {});
bus.publish("bus", {});
events.publish("orders.new", {});
