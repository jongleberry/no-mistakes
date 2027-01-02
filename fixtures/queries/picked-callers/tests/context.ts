type Box = { tools: Pick<typeof import("../lib/ink"), "dye"> };
export function sample(box: Box) { box.tools.dye(1); }
function other(box: { tools: { dye(n: number): void } }) { box.tools.dye(2); }
function shadow(box: Box) {
  return (box: { tools: { dye(n: number): void } }) => box.tools.dye(3);
}
type Palette = Pick<typeof import("../lib/index"), "dye" | "Paint">;
export const tint = (palette: Palette) => palette.dye(4);
function local(box: Box) {
  const tools = { dye(n: number) {} };
  tools.dye(1);
  box.tools.dye.toString();
}
