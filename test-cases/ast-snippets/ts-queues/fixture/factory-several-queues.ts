import { createQueue } from "@factory/pkg";

wrap(createQueue("nested"));
export const dynamic = createQueue(process.env.QUEUE);
export const emails = createQueue("emails");
export const sms = createQueue("sms") as Queue, reports = createQueue("reports")!;
