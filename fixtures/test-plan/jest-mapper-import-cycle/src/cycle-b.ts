import { cycleA } from "./cycle-a";
import { kind } from "@shared/util";
export const cycleB = () => (kind ? kind : cycleA());
