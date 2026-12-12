import { globSync, readdirSync } from "node:fs";
import { join } from "node:path";

const child = "cases";
const root = `${import.meta.dirname}/fixtures`;
globSync("*.json", { cwd: root });
readdirSync(join(root, "cases"));
readdirSync(`${import.meta.dirname}/fixtures/${child}`);
const suite = "cases\\nested";
readdirSync(`${import.meta.dirname}/${suite}/fixtures`);

import { globSync as list } from "glob";
list(["*.ts"], { cwd: `${import.meta.dirname}/src\\nested` });

const stepped = "cases\\nested/../data";
readdirSync(`${import.meta.dirname}/${stepped}/fixtures`);
readdirSync(`${import.meta.dirname}/${suite}/fixtures/../src`);
readdirSync(`${join(__dirname, "fixtures")}/cases`);
readdirSync(`${join(__dirname, "fixtures")}/../src`);
async function fixtureDir() {
  return join(import.meta.dirname, "fixtures");
}
const arrowDir = async () => join(import.meta.dirname, "fixtures");
const expressionDir = async function () {
  return join(import.meta.dirname, "fixtures");
};
readdirSync(`${fixtureDir()}/cases`);
readdirSync(`${arrowDir()}/cases`);
readdirSync(`${expressionDir()}/cases`);
