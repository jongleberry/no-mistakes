import { Shape } from "../../strict/shapes";
declare function mark(...args: unknown[]): void;
export class Canvas {
  @mark get outline() { return null!; }
  set outline(value: Shape) {}
}
