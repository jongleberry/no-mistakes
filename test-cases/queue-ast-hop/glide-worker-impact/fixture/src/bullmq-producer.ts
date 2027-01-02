import { bull } from "./bullmq-queues";
export const enqueue = () => bull.add("own", {});
