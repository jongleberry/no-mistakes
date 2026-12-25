import { createQueue } from "./factory";
import { firstReady } from "./first-ready";

const emailsQueue = createQueue("emails");
const smsQueue = createQueue("sms");

export { emailsQueue as mailQueue };
export default smsQueue;
export let currentQueue = createQueue("emails");
export const anyQueue = firstReady(emailsQueue, smsQueue);

export function useSms() {
  currentQueue = smsQueue;
}
