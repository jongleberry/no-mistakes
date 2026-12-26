import { Shape } from "./shapes";
import { Shape as Written } from "./shapes.d.ts";
import { Shape as Emitted } from "./shapes.js";
import { Outline } from "@parts/outline";

export function sides(shape: Shape, written: Written, emitted: Emitted): Outline {
  return { sides: shape.sides + written.sides + emitted.sides };
}
