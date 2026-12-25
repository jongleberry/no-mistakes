import { join } from "node:path";
import { Shape } from "../src/shape";

export const label = join("shape", String(new Shape().sides));
