import { Broadcast } from "glide-mq";

new Broadcast("events").publish("created", {});

export function send(stream: Broadcast) {
  stream.publish("updated", {});
}
