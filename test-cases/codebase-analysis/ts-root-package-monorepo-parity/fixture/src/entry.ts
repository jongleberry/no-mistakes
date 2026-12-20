import { rootHelper } from "#root";
import { rootHelper as selfRoot } from "mono-root/root";
import { appFn } from "@mono/app";

export const combined = [rootHelper, selfRoot, appFn];
