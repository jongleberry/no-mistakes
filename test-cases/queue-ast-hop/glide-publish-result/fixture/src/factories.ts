import { Broadcast } from "glide-mq";
import Redis from "ioredis";

const orders = new Broadcast("orders");
export function getBroadcast() {
  return orders;
}
export const makeBroadcast = () => new Broadcast("orders");
export function cache() {
  new Broadcast("unused");
  return new Redis();
}
