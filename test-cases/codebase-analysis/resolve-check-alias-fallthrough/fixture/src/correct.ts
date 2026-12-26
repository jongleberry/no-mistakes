import { mix } from "paint-kit";
import { rinse } from "paint-kit/brushes";
import { roll } from "paint-kit/tools/roller";
import { scale } from "plain-kit/lib/scale";
import { ruler } from "plain-kit/lib";
import { sweep } from "brush-set";
import { stroke } from "brush-set/strokes";
import { tone } from "mapped-kit/tone";
import { old } from "legacy-kit";
import { here } from "star-kit/here";
import { typed } from "star-kit/typed";
import { frame } from "@mural/frames";
import { readFileSync } from "node:fs";
import { join } from "path";
import { sep } from "path/posix";
import { test } from "node:test";
import { expect } from "bun:test";
import { shimmed } from "shimmed";

export const used = [
  mix,
  rinse,
  roll,
  scale,
  ruler,
  sweep,
  stroke,
  tone,
  old,
  here,
  typed,
  frame,
  readFileSync,
  join,
  sep,
  test,
  expect,
  shimmed,
];
