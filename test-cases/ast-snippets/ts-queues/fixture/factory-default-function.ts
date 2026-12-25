import { createQueue } from "@factory/pkg";

export default function emails() {
  return createQueue("emails");
}
export const smsQueue = createQueue("sms");
