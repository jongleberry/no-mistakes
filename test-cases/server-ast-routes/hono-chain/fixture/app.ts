import { Hono } from "hono";
import { birds } from "./birds";
export default new Hono().route("/park", birds);
