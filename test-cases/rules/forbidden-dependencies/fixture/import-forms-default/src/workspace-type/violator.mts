import type { WsShape } from "@acme/forbidden-ws";
import type { Worker } from "worker_threads";
export type { Listener } from "../missing/listener";

export type WorkspaceTypeBundle = [WsShape, Worker, Listener];
