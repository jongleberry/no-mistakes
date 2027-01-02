import { Broadcast, Queue } from "glide-mq";

class Reassigned {
  static q = new Queue("mail", {});
  bus = new Broadcast("orders", {});
  change() { this.bus = new Broadcast("elsewhere", {}); }
}
Reassigned.q = new Queue("other", {});
Reassigned.q.add("ignore", {});
const changed = new Reassigned();
changed.bus.publish("ignore", {});

class Cache {
  bus = { publish() {} };
  q = new Set();
}
const cache = new Cache();
cache.q.add("ignore");
cache.bus.publish();
const queues = { mail: new Queue("mail", {}) };
queues.mail = new Queue("replacement", {});
queues.mail.add("ignore", {});
import * as ns from "./index";
ns.service.q = new Queue("changed", {});
ns.service.q.add("ignore", {});
