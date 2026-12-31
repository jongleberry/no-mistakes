import * as mq from "glide-mq";
const q = new mq.Queue("linked");
q.addAndWait("wait", {});
q.upsertJobScheduler("a", {}, { name: "timer", ...{ data: {} } } as const);
q.upsertJobScheduler("b", {}, { name: "maybeTimer", ...overrides });
q.upsertJobScheduler("c", {}, { name: "maybeMissing", ...overrides });
