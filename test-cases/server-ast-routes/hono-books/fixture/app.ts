import { Hono } from "hono";
import { zValidator } from "@hono/zod-validator";
import { basicAuth as check } from "hono/basic-auth";
import { bearerAuth } from "hono/bearer-auth";
import { etag } from "hono/etag";
import { bodyLimit } from "hono/body-limit";
import * as headers from "hono/secure-headers";
import { custom, build, shelf } from "./helpers.ts";
const list = c => c.text("books");
const create = c => c.text("saved");
const app = new Hono();
app.get("/books", list).post(zValidator("json", schema), create).patch(create);
app.put(check(options), create).delete(bearerAuth(options), create);
app.get(etag(), list).post(bodyLimit(options), create);
app.options(headers.secureHeaders(), list);
app.get(shelf).post(custom(), create).patch(create);
app.put(plugins.guard(), create).delete(create);
app.get(build(), list).post(create);
app.get("/known", list).put(String("/other"), create).patch(create);
const path = () => "/different";
app.get("/local", list).post(path(), create).delete(create);
function register(zValidator) {
  app.get("/shadow", list).post(zValidator(), create).put(create);
}
import { basicAuth } from "other/auth";
app.get("/other", list).post(basicAuth(), create).patch(create);
const guard = check(options);
app.get("/saved", list).post(guard, create);
