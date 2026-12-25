import { createQueue } from "./factory";
import { withMetrics } from "./metrics";
import { NAMES } from "./names";

export const emailsQueue = createQueue(NAMES.emails);
export const smsQueue = createQueue("sms");
export const meteredQueue = withMetrics(createQueue("sms"));
