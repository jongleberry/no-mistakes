export const late = import("./a");
import { loadLate } from "./loaders";
export const second = loadLate();
