import { createQueue } from "@factory/pkg";

export const smsQueue = createQueue("sms") satisfies Queue;
export default (createQueue("emails") satisfies Queue);
