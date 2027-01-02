import { Broadcast } from "glide-mq";
import type { Broadcast as Stream } from "glide-mq";
import type * as mq from "glide-mq";
import type { Broadcast as Other } from "another-package";

const orders = new Broadcast("orders", {});
function go(x: Broadcast) {
  return x.publish("orders.created", {});
}
go(orders);
declare const events: Stream;
events.publish("events.created", {});
class Service {
  stream: mq.Broadcast;
  send() {
    this.stream.publish("service.created", {});
  }
}

function unrelated(x: Other, client: unknown, queue: mq.Queue) {
  x.publish("other", {});
  client.publish("unknown", {});
  queue.publish("plain", {});
}

function shadow<Broadcast>(x: Broadcast) {
  x.publish("shadowed", {});
}
