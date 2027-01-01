import { alpha } from "./queues";
export const enqueue = () => alpha.addBulk([{ name: "bulk", data: {} }]);
