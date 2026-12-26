import type { Ink } from './ink';
export const mix = ((s: string) => s) as Ink;
export const gloss = (function (s: string) { return s; }) satisfies Ink;
export const glaze = <Ink>(((s: string) => s)!);
export const shade = ((<T>(value: T) => value)<Ink>);
export const dip = ((s: Ink) => s) as unknown as <Ink>(s: Ink) => Ink;
