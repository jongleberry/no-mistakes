import { Base } from "./base";

class Child extends Base {
  request() { return fetch("/child"); }
}
const child = new Child();

export function Indirect(column = child) {
  return column.render.call(column);
}
