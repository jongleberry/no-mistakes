import pad from "left-pad";
import { readFileSync } from "node:fs";
import { db } from "../server/db";

export const rate = db + pad(readFileSync("rate").length);
