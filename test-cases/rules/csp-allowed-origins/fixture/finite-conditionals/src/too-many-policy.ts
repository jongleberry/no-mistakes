declare const c1: boolean;
declare const c2: boolean;
declare const c3: boolean;
declare const c4: boolean;
declare const c5: boolean;

const p1 = c1 ? "a" : "b";
const p2 = c2 ? "c" : "d";
const p3 = c3 ? "e" : "f";
const p4 = c4 ? "g" : "h";
const p5 = c5 ? "i" : "j";
export const policy = `connect-src https://${p1}${p2}${p3}${p4}${p5}.example`;
