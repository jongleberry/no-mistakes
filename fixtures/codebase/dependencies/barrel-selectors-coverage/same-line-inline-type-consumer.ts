import { alpha, type BetaType } from "./barrel"; export type Inline = import("./barrel").BetaType;
export const used: [typeof alpha, BetaType | null] = [alpha, null];
