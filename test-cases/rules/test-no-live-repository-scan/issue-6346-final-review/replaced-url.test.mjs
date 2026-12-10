import { readdirSync } from "node:fs";
import { URL as NodeURL } from "node:url";

const fixtureBase = new NodeURL("./fixtures/", import.meta.url);
readdirSync(new NodeURL("/src", fixtureBase));
readdirSync(new NodeURL(process.env.SCAN_PATH, fixtureBase));
readdirSync(new NodeURL("/src", import.meta.url));
readdirSync(new NodeURL("./fixtures", import.meta.url));
