import { render } from "@example/render";

export function broken(document: unknown) {
  return `${render(document)} FROM t WHERE`;
}
