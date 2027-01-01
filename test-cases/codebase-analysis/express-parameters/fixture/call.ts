import request from "supertest";
import { api } from "./routes.ts";
console.log((await request(api).get("/catalog/items")).status);
console.log((await request(api).get("/catalog/orders")).status);
