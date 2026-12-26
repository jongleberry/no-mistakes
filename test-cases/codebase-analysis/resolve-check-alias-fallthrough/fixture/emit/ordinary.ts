import { Shape } from "../strict/shapes";
declare function mark(target: Function): void;
export class Sketch {
  constructor(public shape: (Shape)) {}
}
