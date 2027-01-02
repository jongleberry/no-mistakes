export function dye(n: number) {}
const text = "a b c";
dye(0);
export class Pigment extends Error {}
new Pigment("local");
declare function makeClass(): { (shade: string): void; new (): object };
export const Paint = makeClass();
export { Paint as Tint };
export const Primer = makeClass();
