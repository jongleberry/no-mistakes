import { expect as check } from "vitest";
import { render as paint, preview } from "tile-kit";
import * as tiles from "tile-kit";
import { render } from "other-kit";

async function redraw() {
  throw new Error("missing tile");
}
const refresh = async () => redraw();
check(() => redraw()).not.toThrow();
check(async () => refresh()).toThrow();
check(refresh).toThrow();
check(() => paint()).toThrow();
check(() => tiles.render()).not.toThrow();
check(function () { return refresh(); }).toThrow();
check(() => { paint(); }).toThrow();
check(redraw()).toThrow();
check(tiles.render).toThrow();
await check(redraw()).rejects.toThrow();
check(() => preview()).toThrow();
check(() => render()).toThrow();
check(() => tiles.preview()).toThrow();
check(() => { throw new Error("offline"); }).toThrow();
check(() => { redraw(); throw new Error("sync"); }).toThrow();
export function local(paint, tiles) {
  check(() => paint()).toThrow();
  check(() => tiles.render()).toThrow();
}
export function custom(expect) {
  expect(redraw).toThrow();
}
check(redraw).toThrow(); // no-mistakes-disable-line test-no-async-to-throw
check(function* () { yield redraw(); }).toThrow();
check(() => {}).toThrow();
check(() => { return; }).toThrow();
check(() => { if (ready) redraw(); }).toThrow();
check.poll(() => redraw()).toThrow();
expect(async function () {}).not.toThrow();
check(() => (async () => redraw())()).toThrow();
check(() => (async function* () { yield 1; })()).toThrow();
check(function () { throw new Error("local"); }).toThrow();
check(() => JSON.parse("{")).toThrow();
check(() => { const value = redraw(); return value; }).toThrow();
check(() => tiles[dynamic]()).toThrow();
check(() => paint(JSON.parse("{"))).toThrow(SyntaxError);
check(() => redraw({ color: getColor() })).toThrow();
check(() => paint({ color: "blue" }, 1)).toThrow();
