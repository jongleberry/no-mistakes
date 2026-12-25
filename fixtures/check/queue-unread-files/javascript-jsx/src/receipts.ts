import { mailQueue } from "../web/mail.mjs";

export const sendReceipt = (id: string) => mailQueue.add("receipt", { id });
