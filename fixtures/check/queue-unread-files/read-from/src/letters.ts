import { letterQueue } from "./shared";

export const send = (id: string) => letterQueue.add("send", { id });
