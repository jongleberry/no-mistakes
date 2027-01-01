import { query } from "@example/db";
import { assertIdentifier } from "./validators";
import { assertRemoteIdentifier } from "@example/sql-identifiers";

declare function assertLegacy(name: string): void;
declare function assertSecond(label: string, name: string): void;
const ALLOWED = new Set(["app", "public"]);
const SCHEMAS = ["app", "public"] as const;

function inlineSet(schema: string) {
  if (!ALLOWED.has(schema)) throw new Error("schema");
  query(`SELECT * FROM ${schema}.stock`);
}
inlineSet(process.env.SCHEMA);

function stmtSet(schema: string) {
  if (!ALLOWED.has(schema)) throw new Error("schema");
  return `SELECT * FROM ${schema}.stock`;
}
query(stmtSet(process.env.SCHEMA));

function forwardSet(schema: string) {
  if (!ALLOWED.has(schema)) throw new Error("schema");
  return schema;
}
query(`SELECT * FROM ${forwardSet(process.env.SCHEMA)}.stock`);

function inlineArray(schema: string) {
  if (!SCHEMAS.includes(schema)) throw new Error("schema");
  query(`SELECT * FROM ${schema}.stock`);
}
inlineArray(process.env.SCHEMA);

function stmtArray(schema: string) {
  if (!SCHEMAS.includes(schema)) throw new Error("schema");
  return `SELECT * FROM ${schema}.stock`;
}
query(stmtArray(process.env.SCHEMA));

function forwardArray(schema: string) {
  if (!SCHEMAS.includes(schema)) throw new Error("schema");
  return schema;
}
query(`SELECT * FROM ${forwardArray(process.env.SCHEMA)}.stock`);

function inlineLocal(schema: string) {
  assertIdentifier(schema);
  query(`SELECT * FROM ${schema}.stock`);
}
inlineLocal(process.env.SCHEMA);

function stmtLocal(schema: string) {
  assertIdentifier(schema);
  return `SELECT * FROM ${schema}.stock`;
}
query(stmtLocal(process.env.SCHEMA));

function forwardLocal(schema: string) {
  assertIdentifier(schema);
  return schema;
}
query(`SELECT * FROM ${forwardLocal(process.env.SCHEMA)}.stock`);

function inlineRemote(schema: string) {
  assertRemoteIdentifier(schema);
  query(`SELECT * FROM ${schema}.stock`);
}
inlineRemote(process.env.SCHEMA);

function stmtRemote(schema: string) {
  assertRemoteIdentifier(schema);
  return `SELECT * FROM ${schema}.stock`;
}
query(stmtRemote(process.env.SCHEMA));

function forwardRemote(schema: string) {
  assertRemoteIdentifier(schema);
  return schema;
}
query(`SELECT * FROM ${forwardRemote(process.env.SCHEMA)}.stock`);

function inlineSecond(schema: string) {
  assertSecond("schema", schema);
  query(`SELECT * FROM ${schema}.stock`);
}
inlineSecond(process.env.SCHEMA);

function stmtSecond(schema: string) {
  assertSecond("schema", schema);
  return `SELECT * FROM ${schema}.stock`;
}
query(stmtSecond(process.env.SCHEMA));

function forwardSecond(schema: string) {
  assertSecond("schema", schema);
  return schema;
}
query(`SELECT * FROM ${forwardSecond(process.env.SCHEMA)}.stock`);

function inlineLegacy(schema: string) {
  assertLegacy(schema);
  query(`SELECT * FROM ${schema}.stock`);
}
inlineLegacy(process.env.SCHEMA);

function stmtLegacy(schema: string) {
  assertLegacy(schema);
  return `SELECT * FROM ${schema}.stock`;
}
query(stmtLegacy(process.env.SCHEMA));

function forwardLegacy(schema: string) {
  assertLegacy(schema);
  return schema;
}
query(`SELECT * FROM ${forwardLegacy(process.env.SCHEMA)}.stock`);

export function fromRequest(request: { schema: string }) {
  inlineSet(request.schema);
  query(stmtSet(request.schema));
  query(`SELECT * FROM ${forwardSet(request.schema)}.stock`);
  inlineArray(request.schema);
  query(stmtArray(request.schema));
  query(`SELECT * FROM ${forwardArray(request.schema)}.stock`);
  inlineLocal(request.schema);
  query(stmtLocal(request.schema));
  query(`SELECT * FROM ${forwardLocal(request.schema)}.stock`);
  inlineRemote(request.schema);
  query(stmtRemote(request.schema));
  query(`SELECT * FROM ${forwardRemote(request.schema)}.stock`);
  inlineSecond(request.schema);
  query(stmtSecond(request.schema));
  query(`SELECT * FROM ${forwardSecond(request.schema)}.stock`);
  inlineLegacy(request.schema);
  query(stmtLegacy(request.schema));
  query(`SELECT * FROM ${forwardLegacy(request.schema)}.stock`);
}

function readSet() {
  const schema = process.env.SCHEMA;
  if (!ALLOWED.has(schema)) throw new Error("schema");
  return `SELECT * FROM ${schema}.stock`;
}
query(readSet());

function readArray() {
  const schema = process.env.SCHEMA;
  if (!SCHEMAS.includes(schema)) throw new Error("schema");
  return `SELECT * FROM ${schema}.stock`;
}
query(readArray());

function readLocal() {
  const schema = process.env.SCHEMA;
  assertIdentifier(schema);
  return `SELECT * FROM ${schema}.stock`;
}
query(readLocal());

function readRemote() {
  const schema = process.env.SCHEMA;
  assertRemoteIdentifier(schema);
  return `SELECT * FROM ${schema}.stock`;
}
query(readRemote());

function readSecond() {
  const schema = process.env.SCHEMA;
  assertSecond("schema", schema);
  return `SELECT * FROM ${schema}.stock`;
}
query(readSecond());

function readLegacy() {
  const schema = process.env.SCHEMA;
  assertLegacy(schema);
  return `SELECT * FROM ${schema}.stock`;
}
query(readLegacy());
