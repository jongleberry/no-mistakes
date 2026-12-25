import * as queues from "./legacy/namespace";

export const send = (id: string) => queues.letterQueue.add("send", { id });
