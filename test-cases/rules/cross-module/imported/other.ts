import { both } from "./helpers";

export const other = () => both(false);
export default () => ({ "data-testid": "other" });
export function conditional(flag: boolean) {
  return flag ? { "data-testid": "a" } : { "data-testid": "b" };
}
