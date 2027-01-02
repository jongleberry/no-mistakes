type Pick<T, K> = { dye(n: number): void };
export function decoy(box: Pick<typeof import("../lib/ink"), "dye">) { box.dye(5); }
