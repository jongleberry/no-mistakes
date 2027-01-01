import type { Broadcast as Bus } from "./barrel";
import type * as mq from "./barrel";
import type { Client } from "./helpers";
export function send(bus: Bus, other: Client) {
  bus.publish("typed", {});
  other.publish("unrelated", {});
}
class Service {
  bus: mq.Broadcast;
  send() { this.bus.publish("typed.field", {}); }
}
export function cast(value: unknown) {
  (value as Bus).publish("asserted", {});
}
