import { createQueue } from "@example/queue-factory";

export const emailsQueue = createQueue("emails");
export const smsQueue = createQueue("sms");
