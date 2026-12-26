import { Shape } from "../../strict/shapes";
declare function mark(target: Function): void;
@mark
export class Sketch {
  constructor(public shape: (Shape | never) & unknown) {}
}
