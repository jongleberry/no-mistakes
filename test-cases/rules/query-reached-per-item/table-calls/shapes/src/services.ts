import createApp from "@example/server";
import { read } from "@example/db";

type Table = Record<string, (id: string) => unknown>;

const root = createApp();

export const childLog: Table = root.child({ name: "child" });
export const sharedApp: Table = createApp();
export const appRoutes: Table = { item: (id) => read(id) };
export const titledApp: Table = createApp();
export const user: Table = { item: (id) => id };
export const team: Table = { item: (id) => read(id) };
