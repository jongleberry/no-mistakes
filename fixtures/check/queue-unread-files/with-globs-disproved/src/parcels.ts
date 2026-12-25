import { parcelQueue } from "./queues";

export const pack = (id: string) => parcelQueue.add("pack", { id });
export const rush = (id: string) => parcelQueue.add("rush", { id }, { priority: 5 });
