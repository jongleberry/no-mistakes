import returnQueue from "./legacy/default";

export const refund = (id: string) => returnQueue.add("refund", { id });
