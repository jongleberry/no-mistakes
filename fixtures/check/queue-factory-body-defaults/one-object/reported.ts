import { createExternalQueue } from "@shop/jobs";
import { createFilledQueue, createPlainQueue, createQueue } from "./create-queue";
import { alertInput } from "./inputs";

const digestInput = { name: "digest", defaultJobOptions: { delay: 5 } };

const mail = createQueue({ name: "mail", defaultJobOptions: { delay: 5 } });
const news = createPlainQueue({ name: "news" });
const digest = createQueue(digestInput);
const filled = createFilledQueue({ name: "filled" });
const external = createExternalQueue({ name: "external" });
const alerts = createQueue(alertInput);
const externalAlerts = createExternalQueue(alertInput);

export async function send(id: string) {
  await mail.add("missing", { id });
  await news.add("missing", { id });
  await digest.add("missing", { id });
  await filled.add("not judged", { id });
  await external.add("not judged", { id });
  await alerts.add("not judged", { id });
  await externalAlerts.add("not judged", { id });
}
