import { Broadcast, BroadcastWorker } from "glide-mq";
import { events, lazy, assign, cached, fallback, make, factory, client } from "./values";
import { events as renamed } from "./values";
import def, { stream, Channel, Subscriber } from "./barrel";
import * as ns from "./barrel";
import { Broadcast as Local } from "./lib";
let nullable: Broadcast | null = null;
let optional: Broadcast | undefined;
let later;
export function init() {
  nullable = new Broadcast("events");
  optional = new Broadcast("events");
  later = new Broadcast("events");
}
nullable?.publish("created", {});
optional!.publish("created", {});
later.publish("created", {});
export function send(a: Broadcast | null, b: Broadcast | undefined) {
  a?.publish("created", {});
  b!.publish("created", {});
  (b as Broadcast).publish("created", {});
}
class Bus {
  bus: Broadcast | null = null;
  start() { this.bus = new Broadcast("events"); }
  send() { this.bus!.publish("created", {}); }
}
let held = make();
var legacy = make();
held.publish("created", {});
legacy.publish("created", {});
events.publish("created", {});
renamed.publish("created", {});
stream.publish("created", {});
def.publish("created", {});
ns.stream.publish("created", {});
lazy().publish("created", {});
assign().publish("created", {});
cached().publish("created", {});
fallback().publish("created", {});
factory().publish("created", {});
const bus = new Local("events");
bus.publish("created", {});
const channel = new Channel("wrapped");
channel.publish("wrapped", {});
new Subscriber("wrapped", async (job) => { if (job.name === "wrapped") return true; });
new BroadcastWorker("events", async (job) => { if (job.name === "created") return true; });
client().publish("quiet", {});
const sure = new Broadcast("events");
sure!.publish("created", {});
(sure as Broadcast).publish("created", {});
require("./values").events.publish("created", {});
const { nested } = bundle();
nested.publish("created", {});
function bundle() { return { nested: new Broadcast("events") }; }
let assigned;
assigned = make();
assigned.publish("created", {});
new Local("events").publish("created", {});
export function wrapped(a: (Broadcast | undefined)) { a!.publish("created", {}); }
let unknown;
unknown = acquire();
unknown.publish("created", {});
const redis = client();
redis.publish("quiet", {});
export function asserted(bus: unknown) { (bus as Broadcast).publish("created", {}); }
import { exported, build } from "./owner";
exported.publish("owned", {});
build().publish("created", {});
