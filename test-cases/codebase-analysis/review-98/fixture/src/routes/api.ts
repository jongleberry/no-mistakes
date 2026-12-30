import http from "../http"; export const GET = () => http.get("/orders");
export function read(http: Map<string, string>) { return http.get("/orders"); }
import client from "../client"; client.post("/orders");
import maybe from "../maybe"; maybe.get("/orders");
