import { Worker, BroadcastWorker } from "glide-mq";
import Jobs, { service as jobs, Other, queues } from "./index";
import * as api from "./index";

Jobs.bus.publish("orders.created", {});
api.Bus.flow.add({ name: "parent", queueName: "audit", data: {} });
jobs.q.add("send", {});
api.service.unknown.add("dynamic", {});
queues.audit.add("record", {});
const local = new api.Bus();
local.q.add("local", {});
Other.q.add("ignore");
new Worker(jobs.q.name, async () => {});
new Worker(queues.audit.name, async () => {});
new BroadcastWorker(api.Bus.bus.name, async () => {}, { subjects: ["orders.*"] });
