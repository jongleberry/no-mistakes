import { mailQueue } from "../../src/queues";

export const enqueueMail = () => mailQueue.add("send", {});
