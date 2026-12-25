import { sharedApp, titledApp } from "./services";
import { shared } from "./shared";

shared.item = (id) => id;
sharedApp.item = (id) => id;
(titledApp as any).locals.title = "Items";
