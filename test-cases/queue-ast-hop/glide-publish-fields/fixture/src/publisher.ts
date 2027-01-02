import * as glide from "glide-mq";

export class Publisher {
  private events = new glide.Broadcast("events");
  private typed: glide.Broadcast = new glide.Broadcast("events");
  private static shared = new glide.Broadcast("events");

  send() {
    this.events.publish("instance", {});
    this.typed.publish("typed", {});
  }

  static send() {
    this.shared.publish("static", {});
  }
}
