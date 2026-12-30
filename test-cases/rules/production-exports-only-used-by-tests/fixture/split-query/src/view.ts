import type { Label } from '../types';
function Label(input: Label) { return input.title; }
export { Label };
export type Result = ReturnType<typeof Label>;
