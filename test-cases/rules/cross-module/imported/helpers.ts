import { other } from "./other";

export function clean(label: string) {
  const title = label.trim();
  return { title };
}

export default function () {
  return { role: "button" };
}

function legacy() {
  return { "data-testid": "tab" };
}

export { clean as renamed, legacy, legacy as old };
export const choice = (flag: boolean) => flag ? { title: "a" } : { role: "tab" };
export const both = (flag: boolean) => flag ? legacy() : other();
export const computed = (key: string) => ({ [key]: true });
export const merged = (props: object) => ({ ...props });

export function changed() {
  return { title: "before" };
}
changed = legacy;

function base() {
  function describe() {
    return "simple";
  }
  return { title: describe() };
}

export const wrapped = () => base();
export const extended = () => ({ ...base(), hidden: false });
export const marked = () => ({ ...legacy(), hidden: true });
export const shadowed = (base: () => object) => base();
