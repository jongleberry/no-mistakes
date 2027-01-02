export * from "@sample/ids";
import { nextId } from "@sample/ids";

declare function wrap(fn: () => string): () => string;
export const wrapped = wrap(nextId);
