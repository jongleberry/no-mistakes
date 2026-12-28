import { createQueue } from "./factory";

export const emailsQueue = createQueue("emails");
export const smsQueue = createQueue("sms");
