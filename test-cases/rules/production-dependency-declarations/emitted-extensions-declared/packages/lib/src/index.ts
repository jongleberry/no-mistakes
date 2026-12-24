import { format } from "./format.js";
import { Panel } from "./panel.js";
import { View } from "./view.jsx";
import { load } from "./load.mjs";
import { version } from "./version.cjs";
import { join } from "./util/index.js";
import { duration } from "./duration.js";
import { describe } from "./described.js";
import { missing } from "./missing.js";
import { slug } from "./slug";
import type { Shape } from "./shape.js";

export async function start(shape?: Shape) {
  const { paint } = await import("./paint.js");
  return [format, Panel, View, load, version, join, duration, describe, missing, slug, paint, shape];
}
