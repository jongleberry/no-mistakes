import { stockQueue } from "./everything";

export const count = (id: string) => stockQueue.add("count", { id });
