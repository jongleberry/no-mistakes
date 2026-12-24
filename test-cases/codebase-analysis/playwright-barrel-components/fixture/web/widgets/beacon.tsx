import { serverApi } from "./client";
import { register } from "./registry";
register("beacon", serverApi.get("/v1/status"));
export const Beacon = () => <i />;
