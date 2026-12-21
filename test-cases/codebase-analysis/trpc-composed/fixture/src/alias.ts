import { trpc } from "./client-api";

const api = trpc;
api.health.query();
