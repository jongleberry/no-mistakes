import { Hono } from "hono";
import { catalog } from "./catalog";

export default new Hono().route("/store", catalog);
