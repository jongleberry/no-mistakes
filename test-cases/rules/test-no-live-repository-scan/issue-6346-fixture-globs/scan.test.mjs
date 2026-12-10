import fastGlob from "fast-glob";
import { globSync } from "node:fs";

globSync("fixtures/[ab].txt");
globSync("fixtures/*.txt");
globSync("fixtures/{a,b}.txt");
globSync("fixtures/file(draft).txt");
globSync("fixtures/@(a|b).txt");

fastGlob.sync("fixtures/file(draft).txt");
