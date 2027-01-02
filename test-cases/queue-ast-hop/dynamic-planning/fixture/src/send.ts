import { mail } from "./jobs";
export const enqueue = () => mail.add("send", {});
