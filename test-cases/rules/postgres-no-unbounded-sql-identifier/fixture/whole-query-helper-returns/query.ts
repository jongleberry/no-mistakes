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
