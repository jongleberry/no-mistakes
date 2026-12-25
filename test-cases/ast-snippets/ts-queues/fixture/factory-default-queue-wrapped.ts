import { createQueue } from "@factory/pkg";

export default traced(createQueue("emails"));
export const smsQueue = createQueue("sms");
