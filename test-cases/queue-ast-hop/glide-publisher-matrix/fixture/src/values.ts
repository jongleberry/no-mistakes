import { Broadcast } from "glide-mq";
import Redis from "ioredis";

export let events: Broadcast;
export function init() { events = new Broadcast("events"); }
export default events;
let singleton;
export function lazy() {
  singleton ??= new Broadcast("events");
  return singleton;
}
export const assign = () => singleton = new Broadcast("events");
export const cached = () => singleton ??= new Broadcast("events");
export const fallback = () => singleton || new Broadcast("events");
export const make = () => new Broadcast("events");
export const factory = () => make();
export const redis = () => new Redis();
export const client = () => redis();
