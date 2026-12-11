import { serverApi } from "./client";
import { getUnrelated } from "./totals";

export function getPalette() {
  return serverApi.get("/v1/palette");
}

export const paletteSize = getUnrelated();
