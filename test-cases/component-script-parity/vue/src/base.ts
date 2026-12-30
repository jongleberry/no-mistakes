export class Bad extends Error {}
export function readUser() { return 1; }
export function timer() {}
export function helper() { timer(); }
export const usedValue = 42;
export const unusedValue = 0;
export function barrier(fn: () => void) { fn(); }
