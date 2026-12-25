import { createQueue } from "@factory/pkg";

export const direct = createQueue("direct");
const renamed = createQueue("renamed");
const main = createQueue("default");
const hidden = createQueue("private");
export let reassignable = createQueue("reassignable");
export const { destructured } = createQueue("destructured");
export const wrapped = traced(createQueue("nested"));
createQueue("statement");

export { direct as alsoDirect, renamed as mail };
export default main;
export * from "./other-queues";
export function traced<T>(queue: T) {
  return hidden && queue;
}
