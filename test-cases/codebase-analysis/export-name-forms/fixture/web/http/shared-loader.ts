import { cache } from "react";
import { serverApi } from "./client";

const loadShared = async () => serverApi.get("/v1/shared");

export const getSharedAlpha = cache(loadShared);
export const getSharedBeta = cache(loadShared);
