import { cva } from "./cva";
export const button = cva("base");
export function plain(n: number) { return n; }
export let replaced = cva("old");
replaced = cva("new");
