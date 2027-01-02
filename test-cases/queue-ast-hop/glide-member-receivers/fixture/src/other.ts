import { Queue, FlowProducer, Broadcast } from "glide-mq";

class Local {
  static flow = new FlowProducer({});
  static bus = new Broadcast("orders", {});
  static q = new Queue(process.env.QUEUE, {});
}
Local.flow.add({ name: "local-flow", queueName: "audit", data: {} });
Local.bus.publish("orders.updated", {});
Local.q.add("local-dynamic", {});
function shadow(Local: { q: Set<string> }) {
  Local.q.add("ignore");
}
