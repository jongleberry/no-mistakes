import * as glide from "./barrel";
class Bus {
  stream = new glide.Broadcast("fields");
  send() { this.stream.publish("updated", {}); }
}
class Subscriber extends glide.BroadcastWorker {
  constructor() {
    super("fields", async job => {
      if (job.name === "updated") return job.data;
    });
  }
}
