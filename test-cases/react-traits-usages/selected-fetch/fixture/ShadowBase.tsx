import { Base as Error } from "./base";

class Child extends Error {
  request() { return fetch("/shadow"); }
}
const item = new Child();

export function Shadow(column = item) {
  return column.render();
}
