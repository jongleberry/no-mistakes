import { ACTIVE_LOCKED } from "./barrel.mts";

const inner = () => ACTIVE_LOCKED;
export const pick = () => inner();
