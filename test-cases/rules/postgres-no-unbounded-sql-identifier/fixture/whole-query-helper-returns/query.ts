import { query } from "@example/db";
import { tables } from "./tables";
import "./write";

function inventory() {
  return `SELECT sku FROM ${process.env.WAREHOUSE}.stock`;
}
query(inventory());

const filtered = (schema: string, count: number) =>
  `SELECT sku FROM ${schema}.stock WHERE units > ${count}`;
query(filtered(process.env.REGION, Number(process.env.MIN)));
query(filtered("public", Number(process.env.MIN)));

function byValue() {
  return `SELECT sku FROM stock WHERE units > ${process.env.MIN}`;
}
query(byValue());

function uncertain(flag: boolean) {
  if (flag) return `SELECT sku FROM ${process.env.OTHER}.stock`;
  return "SELECT sku FROM stock";
}
query(uncertain(false));

function registry() {
  return `SELECT sku FROM ${tables.stock}`;
}
query(registry());

let replaced = () => `SELECT sku FROM ${process.env.OLD}.stock`;
replaced = () => "SELECT sku FROM stock";
query(replaced());

async function pending() {
  return `SELECT sku FROM ${process.env.ASYNC}.stock`;
}
query(pending());

function collision() {
  return `SELECT sku FROM sql_placeholder_1 WHERE units > ${process.env.MIN}`;
}
query(collision());

function bound() {
  return "SELECT sku FROM stock WHERE units > $1";
}
query(bound(), [process.env.MIN]);

declare function chooseSchema(): string;
function unknownSchema() {
  return `SELECT sku FROM ${chooseSchema()}.stock`;
}
query(unknownSchema());

function scoped() {
  const process = { env: { SCHEMA: "public" } };
  return `SELECT sku FROM ${process.env.SCHEMA}.stock`;
}
query(scoped());

const identity = (name: string) => name;
function archive(schema: string) {
  return `SELECT * FROM ${schema + "_archive"}.stock`;
}
query(archive("public"));
query(archive(process.env.INPUT));
function nested(schema: string) {
  return `SELECT * FROM ${`${schema}_archive`}.stock`;
}
query(nested("public"));
query(nested(process.env.INPUT));
function coalesced(schema: string) {
  return `SELECT * FROM ${schema ?? "x"}.stock`;
}
query(coalesced("public"));
query(coalesced(process.env.INPUT));
function fallback(schema: string) {
  return `SELECT * FROM ${schema || "x"}.stock`;
}
query(fallback("public"));
query(fallback(process.env.INPUT));
function forwarded(schema: string) {
  return `SELECT * FROM ${identity(schema)}.stock`;
}
query(forwarded("public"));
query(forwarded(process.env.INPUT));
function lower(schema: string) {
  return `SELECT * FROM ${schema.toLowerCase()}.stock`;
}
query(lower("PUBLIC"));
function chosen(schema: string) {
  return `SELECT * FROM ${schema ? schema : "x"}.stock`;
}
query(chosen("public"));
query(chosen(process.env.INPUT));
function field(schema: { name: string }) {
  return `SELECT * FROM ${schema.name}.stock`;
}
query(field({ name: "public" }));

const sorted = (schema: string, direction: string) =>
  `SELECT * FROM ${schema}.stock ORDER BY sku ${direction}`;
query(sorted(process.env.SCHEMA, "ASC"));

function limited(schema: string, count: number) {
  return `SELECT * FROM ${schema + "_archive"}.stock WHERE units > ${count}`;
}
query(limited("public", Number(process.env.MIN)));

function alias(schema: string) {
  const table = schema;
  return `SELECT * FROM ${table}.stock`;
}
query(alias("public"));
query(alias(process.env.INPUT));

function localArchive(schema: string) {
  const table = schema + "_archive";
  return `SELECT * FROM ${table}.stock`;
}
query(localArchive("public"));
query(localArchive(process.env.INPUT));

function localLower(schema: string) {
  const table = schema.toLowerCase();
  return `SELECT * FROM ${table}.stock`;
}
query(localLower("public"));
query(localLower(process.env.INPUT));

function viaAlias(schema: string) {
  const alias = schema;
  const table = alias;
  return `SELECT * FROM ${table.toLowerCase()}.stock`;
}
query(viaAlias("public"));
query(viaAlias(process.env.INPUT));

function indirect(schema: string) {
  const alias = schema;
  const table = alias + "_archive";
  return `SELECT * FROM ${table}.stock`;
}
query(indirect("public"));
query(indirect(process.env.INPUT));

function destructured(options: { name: string }) {
  const { name: table } = options;
  return `SELECT * FROM ${table}.stock`;
}
query(destructured({ name: "public" }));
query(destructured({ name: process.env.INPUT }));

function restSchema(...schemas: string[]) {
  return `SELECT * FROM ${schemas[0]}.stock`;
}
query(restSchema("public"));
query(restSchema(process.env.INPUT));

function restAlias(...schemas: string[]) {
  const [table] = schemas;
  return `SELECT * FROM ${table}.stock`;
}
query(restAlias("public"));
query(restAlias(process.env.INPUT));

function aliasChain(schema: string) {
  const name = schema;
  const table = name;
  return `SELECT * FROM ${table}.stock`;
}
query(aliasChain("public"));
query(aliasChain(process.env.INPUT));

function parameterField({ name }: { name: string }) {
  return `SELECT * FROM ${name}.stock`;
}
query(parameterField({ name: "public" }));
query(parameterField({ name: process.env.INPUT }));

function independent(schema: string) {
  const table = process.env.SEPARATE;
  return `SELECT * FROM ${table}.stock WHERE sku = ${schema}`;
}
query(independent("public"));

declare const KEY: string;
declare const names: string[];
declare const i: number;
declare const flag: boolean;
declare const name: string;

function dynamicEnv() {
  return `SELECT * FROM ${process.env[KEY]}.stock`;
}
query(dynamicEnv());
function dynamicName() {
  return `SELECT * FROM ${names[i]}.stock`;
}
query(dynamicName());
function logical() {
  return `SELECT * FROM ${flag && name}.stock`;
}
query(logical());
function embedded() {
  return `SELECT * FROM ${"prefix_" + names[i]}.stock`;
}
query(embedded());
function literalChoice() {
  return `SELECT * FROM ${flag ? "app" : "public"}.stock`;
}
query(literalChoice());

function dynamicFallback() {
  return `SELECT * FROM ${names[i] ?? "public"}.stock`;
}
query(dynamicFallback());
query(alias(names[i]));
query(alias(flag ? "app" : "public"));
query(sorted("public", "ASC"));

function conditionalSchema(useApp: boolean) {
  return `SELECT * FROM ${useApp ? "app" : "public"}.stock`;
}
query(conditionalSchema(flag));

const SAFE = new Set(["app", "public"]);
function partlyChecked(schema: string) {
  if (flag) return schema;
  if (!SAFE.has(schema)) throw new Error("schema");
  return schema;
}
query(`SELECT * FROM ${partlyChecked(process.env.INPUT)}.stock`);

function concatenated() {
  return "SELECT * FROM " + process.env.SCHEMA + ".stock";
}
query(concatenated());

function storedTemplate() {
  const sql = `SELECT * FROM ${process.env.SCHEMA}.stock`;
  return sql;
}
query(storedTemplate());

function literal() {
  return "SELECT * FROM public.stock";
}
query(literal());

function literalTemplate() {
  return `SELECT * FROM public.stock`;
}
query(literalTemplate());
