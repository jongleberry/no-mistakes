import express, { Router } from "express";
import cors from "cors";
import helmet from "helmet";
import { rateLimit } from "express-rate-limit";
import compression from "compression";
import cookieParser from "cookie-parser";
import { middleware as requestContext } from "express-http-context";
import passport from "passport";
import { auth, accounts, PATH } from "./accounts.js";

const ok = (_req, res) => res.sendStatus(200);
function requireAuth() {
  return auth;
}

export function createApp() {
  const app = express();
  if (process.env.CORS) app.use(cors());
  app.use(helmet());
  const limiter = rateLimit({ limit: 100 });
  app.use(limiter);
  app.use(compression());
  app.use(cookieParser());
  app.use(requestContext);
  app.get("/health", ok);
  const users = Router();
  users.get("/users", ok);
  app.use("/api", users);
  return app;
}

export async function bootstrap() {
  const server = express();
  server.get("/ready", ok);
  return server;
}

export const listen = () => {
  let app = express();
  app.get("/live", ok);
  return app.listen(3000);
};

const app = express();
const json = Router();
json.post("/events", ok);
app.use(express.json(), json);
const secure = Router();
secure.get("/secure", ok);
app.use(requireAuth(), secure);
const settings = Router();
settings.get("/settings", ok);
app.use(auth, settings);
const profile = Router();
profile.get("/profile", ok);
const session = passport.authenticate("jwt");
app.use(session, profile);
const members = Router();
members.get("/members", ok);
app.use(passport.session, members);
const status = Router();
status.get("/status", ok);
app.use(accounts, status);
status.route(PATH).get(ok);

export const createAdmin = () => {
  let admin = Router();
  admin.get("/admin", ok);
  return admin;
};
