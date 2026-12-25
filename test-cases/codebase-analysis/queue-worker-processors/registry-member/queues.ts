import { createQueue } from "./factory";

export const messagesQueue = createQueue("messages");
export const emailsQueue = createQueue("emails");
