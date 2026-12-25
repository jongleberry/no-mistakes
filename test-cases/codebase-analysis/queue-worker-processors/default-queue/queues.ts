import { createQueue } from "./factory";

export default createQueue("emails");
export const smsQueue = createQueue("sms");
