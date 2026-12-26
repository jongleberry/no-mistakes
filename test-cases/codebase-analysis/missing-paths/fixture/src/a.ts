import { line } from "charts/line.js";
import { b } from "./b";
import { staged } from "./staged";
import { unstaged } from "./unstaged";

export const a = line(b + staged + unstaged);
