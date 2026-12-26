import { Shape } from "../../strict/shapes";
declare function mark(target: Function): void;
@mark
export class Canvas<T> {
  constructor(public outline: T extends string ? Shape : string) {}
}
