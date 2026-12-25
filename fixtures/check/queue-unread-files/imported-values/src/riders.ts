import riderQueue from "./rider-default";

export const assign = (id: string) => riderQueue.add("assign", { id });
