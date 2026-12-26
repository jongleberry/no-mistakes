import { createExternalQueue } from "@shop/jobs";
import { createFilledQueue, createPlainQueue, createQueue } from "./create-queue";

const digestInput = { name: "digest", defaultJobOptions: { attempts: 3 } };

const mail = createQueue({ name: "mail", defaultJobOptions: { attempts: 3 } });
const news = createPlainQueue({ name: "news", defaultJobOptions: { attempts: 3 } });
const digest = createQueue(digestInput);
const filled = createFilledQueue({ name: "filled", defaultJobOptions: { attempts: 3 } });
const external = createExternalQueue({ name: "external", defaultJobOptions: { attempts: 3 } });

export async function send(id: string) {
  await mail.add("clean", { id });
  await news.add("clean", { id });
  await digest.add("clean", { id });
  await filled.add("clean", { id });
  await external.add("clean", { id });
}
