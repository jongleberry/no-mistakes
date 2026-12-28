import { build } from "external-config";

export const label = "ci";
export type Label = typeof label;
export function helper() {
  return build(label);
}
