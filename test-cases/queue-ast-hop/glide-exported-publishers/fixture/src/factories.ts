import { Broadcast } from "glide-mq";
import Redis from "ioredis";

export function makeBroadcast() {
  return new Broadcast("orders");
}

export function makeCache() {
  return new Redis();
}
