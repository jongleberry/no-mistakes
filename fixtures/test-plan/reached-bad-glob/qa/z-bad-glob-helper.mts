import { globSync } from "glob";
import { seed } from "../src/entry.mts";

export const scan = () => {
  void seed;
  return globSync("data/[unclosed");
};
