import { Broadcast } from "glide-mq";

function make() {
  return new Broadcast("events");
}

make().publish("created", {});
const stream = make();
stream.publish("updated", {});
export class Publisher {
  private events = make();

  send() {
    this.events.publish("stored", {});
  }
}
