import { Broadcast as Events } from "glide-mq";
import * as bus from "glide-mq";
import type { Broadcast } from "glide-mq";

function send(stream: bus.Broadcast) {
  stream.publish("event", {});
}
const events: Broadcast = load();
events.publish("event", {});
class Publisher {
  constructor(private readonly output: Events) {}
  send() {
    this.output.publish("event", {});
  }
}
