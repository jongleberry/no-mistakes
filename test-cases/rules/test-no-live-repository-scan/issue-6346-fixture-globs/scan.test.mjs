import { globSync } from "node:fs";

globSync("fixtures/[ab].txt");
globSync("fixtures/*.txt");
globSync("fixtures/{a,b}.txt");
