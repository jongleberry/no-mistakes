import { createQueue } from "@factory/pkg";

export default createQueue("emails");
export const smsQueue = createQueue("sms");
