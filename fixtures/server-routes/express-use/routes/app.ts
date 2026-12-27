import express, { Router, type RequestHandler } from "express";
import cors from "cors";
import helmet from "helmet";
import { createAuth, guards, auth, fallback } from "./auth";

const app = express();
const { requireAuth } = createAuth();
const accounts = Router();
accounts.get("/accounts", handler);
app.use(requireAuth, accounts);

export function createApp(injected: RequestHandler) {
  const server = express();
  const users = Router();
  users.get("/users", handler);
  server.use(injected, users);
  return server;
}

const events = Router();
events.get("/events", handler);
app.use([cors(), helmet()], events);
const sessions = Router();
sessions.get("/sessions", handler);
app.use(isProd ? auth : fallback, sessions);
const settings = Router();
settings.get("/settings", handler);
app.use(auth as RequestHandler, settings);
const reports = Router();
reports.get("/reports", handler);
app.use(auth || fallback, reports);
const billing = Router();
billing.get("/billing", handler);
app.use(guards[0], billing);
const storage = Router();
storage.get("/storage", handler);
app.use(auth!, storage);
const member = guards.required;
const logs = Router();
logs.get("/logs", handler);
app.use(member, logs);
const loaded = await loadGuard();
const alerts = Router();
alerts.get("/alerts", handler);
app.use(loaded, alerts);
let active = auth;
active = fallback;
const history = Router();
history.get("/history", handler);
app.use(active, history);
const imported = Router();
imported.get("/imported", handler);
app.use(auth, imported);
