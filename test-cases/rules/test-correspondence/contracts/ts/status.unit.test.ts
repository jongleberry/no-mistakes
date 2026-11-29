import { status } from "./status";

if (status !== "ready") throw new Error("Unexpected status");
