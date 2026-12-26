// Two processors are declared before their workers. The first worker comes
// from a namespace factory, and the second is a raw Worker on another queue.
import { Queue, Worker } from "glide-mq";
import * as mq from "glide-mq";
import { sweep } from "@fixture/maintenance";

const maintenance = new Queue("maintenance");
const audit = new Queue("audit");

export async function schedule() {
  await maintenance.add("daily", {}, { attempts: 1, ordering: { key: "first" } });
  await maintenance.add("daily", {}, { attempts: 1, ordering: { key: "second" } });
  await audit.add("audited", {}, { attempts: 1, ordering: { key: "audit" } });
  await audit.add("unhandled", {}, { attempts: 1, ordering: { key: "audit" } });
}

const processMaintenance = async (job: { name: string }) => {
  switch (job.name) {
    case "daily":
      return sweep();
  }
};

mq.createWorker("maintenance", processMaintenance);

const processAudit = async (job: { name: string }) => {
  switch (job.name) {
    case "audited":
      return;
  }
};

new Worker("audit", processAudit);
