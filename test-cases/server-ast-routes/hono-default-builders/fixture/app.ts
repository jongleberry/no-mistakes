import { Hono } from "hono";
import changed from "./changed";
import constant from "./constant";
import direct from "./direct";
const app = new Hono();
const handler = async (_, next) => next();
app.use(changed(), handler);
app.use(constant(), handler);
app.use(direct(), handler);
