import { readdirSync } from "node:fs";
import { URL as NodeURL } from "node:url";

const fixtureBase = new NodeURL("./fixtures/", import.meta.url);
readdirSync(new NodeURL("/src", fixtureBase));
readdirSync(new NodeURL(process.env.SCAN_PATH, fixtureBase));
readdirSync(new NodeURL("/src", import.meta.url));
readdirSync(new NodeURL("./fixtures", import.meta.url));
const directory = "src";
readdirSync(new NodeURL(`./${directory}`, import.meta.url));
readdirSync(new NodeURL(`./${process.env.SCAN_PATH}`, import.meta.url));
readdirSync(new NodeURL("./fixtures/test data", import.meta.url));
readdirSync(new NodeURL("./fixtures/%2e%2e/src", import.meta.url));
