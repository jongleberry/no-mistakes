import { dualShared } from "./dual-queues";
export const enqueue = () => dualShared.add("dual-shared-legacy", {});
