import { alpha } from "./queues";
export const enqueue = () => alpha.addAndWait("wait", {});
