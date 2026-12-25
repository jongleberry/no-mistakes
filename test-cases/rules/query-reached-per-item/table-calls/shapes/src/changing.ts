import { read } from "@example/db";
import * as nsTables from "./ns-tables";
import { sharedApp, titledApp } from "./services";
import { shared } from "./shared";

shared.item = (id) => id;
sharedApp.item = (id) => id;
(titledApp as any).locals.title = "Items";
nsTables.crossFileLoaders.item = (id) => read(id);
