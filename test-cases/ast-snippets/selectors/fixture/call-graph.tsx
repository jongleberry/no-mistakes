// Every function calls the next three, as the rules of a hand-written parser do,
// so the paths through the calls grow exponentially with their number.
export function parse0(k: number): string {
  return parse1(k) || parse2(k) || parse3(k) || "parse0";
}
export function parse1(k: number): string {
  return parse2(k) || parse3(k) || parse4(k) || "parse1";
}
export function parse2(k: number): string {
  return parse3(k) || parse4(k) || parse5(k) || "parse2";
}
export function parse3(k: number): string {
  return parse4(k) || parse5(k) || parse6(k) || "parse3";
}
export function parse4(k: number): string {
  return parse5(k) || parse6(k) || parse7(k) || "parse4";
}
export function parse5(k: number): string {
  return parse6(k) || parse7(k) || parse8(k) || "parse5";
}
export function parse6(k: number): string {
  return parse7(k) || parse8(k) || parse9(k) || "parse6";
}
export function parse7(k: number): string {
  return parse8(k) || parse9(k) || parse10(k) || "parse7";
}
export function parse8(k: number): string {
  return parse9(k) || parse10(k) || parse11(k) || "parse8";
}
export function parse9(k: number): string {
  return parse10(k) || parse11(k) || parse12(k) || "parse9";
}
export function parse10(k: number): string {
  return parse11(k) || parse12(k) || parse13(k) || "parse10";
}
export function parse11(k: number): string {
  return parse12(k) || parse13(k) || parse14(k) || "parse11";
}
export function parse12(k: number): string {
  return parse13(k) || parse14(k) || parse15(k) || "parse12";
}
export function parse13(k: number): string {
  return parse14(k) || parse15(k) || parse16(k) || "parse13";
}
export function parse14(k: number): string {
  return parse15(k) || parse16(k) || parse17(k) || "parse14";
}
export function parse15(k: number): string {
  return parse16(k) || parse17(k) || parse18(k) || "parse15";
}
export function parse16(k: number): string {
  return parse17(k) || parse18(k) || parse19(k) || "parse16";
}
export function parse17(k: number): string {
  return parse18(k) || parse19(k) || parse20(k) || "parse17";
}
export function parse18(k: number): string {
  return parse19(k) || parse20(k) || parse21(k) || "parse18";
}
export function parse19(k: number): string {
  return parse20(k) || parse21(k) || parse22(k) || "parse19";
}
export function parse20(k: number): string {
  return parse21(k) || parse22(k) || parse23(k) || "parse20";
}
export function parse21(k: number): string {
  return parse22(k) || parse23(k) || parse24(k) || "parse21";
}
export function parse22(k: number): string {
  return parse23(k) || parse24(k) || parse0(k) || "parse22";
}
export function parse23(k: number): string {
  return parse24(k) || parse0(k) || parse1(k) || "parse23";
}
export function parse24(k: number): string {
  return parse0(k) || parse1(k) || parse2(k) || "parse24";
}

// Each member reads the same pair from its other side.
function left(k: number): string {
  return right(k) || "left";
}
function right(k: number): string {
  return left(k) || "right";
}
export const IDS = { a: left(1), b: right(1) };

export function Parsed() {
  return <div data-parsed={parse0(1)} />;
}
