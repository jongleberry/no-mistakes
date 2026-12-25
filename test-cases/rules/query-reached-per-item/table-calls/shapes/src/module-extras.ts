import type { Run } from "./module-types";
import { type Step } from "./module-types";

export const trim = (id: string) => id.trim();
export { Run, Step };
export default function (id: string) {
  return id;
}
export let current = 0;
export declare const injected: string;
