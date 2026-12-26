import { createExternalQueue } from "@fixture/external-queues";
import { QUEUES } from "./queues";

const external = createExternalQueue(QUEUES.billing);
const externalSet = createExternalQueue(QUEUES.billing, {
  defaultJobOptions: { attempts: 3 },
});

export async function send() {
  await external.add("invoice", {});
  await external.add("receipt", {});
  await externalSet.add("invoice", {});
}
