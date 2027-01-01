import { Broadcast } from "glide-mq";
import { BroadcastWorker as A, Broadcast as Maybe } from "./ambiguous";
import { bus } from "./duplicate";
import { BroadcastWorker as B } from "./unreadable";
import { BroadcastWorker as C, remote } from "@local/missing";
new Broadcast("unknown").publish("handled", {});
new A("unknown", async job => { if (job.name === "handled") return true; });
new B("unknown", async job => { if (job.name === "handled") return true; });
new C("unknown", async job => { if (job.name === "handled") return true; });
new Maybe("unknown").publish("maybe", {});
bus.publish("ambiguous", {});
remote.publish("alias", {});
class Client {
  bus = bus;
  send() { this.bus.publish("field", {}); }
}
