import { createQueue } from "./factory";

export const emailsQueue = createQueue("emails");
export const smsQueue = createQueue("sms");
export const reportsQueue = createQueue("reports");
export const auditsQueue = createQueue("audits");
export const pushesQueue = createQueue("pushes");
