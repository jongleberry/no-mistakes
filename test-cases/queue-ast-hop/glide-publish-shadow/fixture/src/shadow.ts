import { Broadcast, BroadcastWorker } from "glide-mq";
import * as mq from "glide-mq";

function send(Broadcast, BroadcastWorker) {
  const events = new Broadcast("events");
  events.publish("test", {});
  new BroadcastWorker("events", async (job) => job.data);
}
function local() {
  class Broadcast {}
  class BroadcastWorker {}
  const events = new Broadcast("events");
  events.publish("local", {});
  new BroadcastWorker("events", async (job) => job.data);
}
function namespaced(mq) {
  const events = new mq.Broadcast("events");
  events.publish("ns", {});
  new mq.BroadcastWorker("events", async (job) => job.data);
}
