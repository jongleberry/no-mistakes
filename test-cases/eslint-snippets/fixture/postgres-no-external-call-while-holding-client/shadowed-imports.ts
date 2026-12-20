import { Pool } from "pg";
import pg = require("pg");
import api = require("service");
import defaultApi from "service";
import { send } from "service";
import * as nsApi from "service";

const pool = new Pool();

interface FakeApi {
  (): Promise<void>;
  send(): Promise<void>;
  Client: new () => { send(): Promise<void> };
}

interface FakePoolLike {
  connect(): Promise<{ release(): void }>;
}

interface FakePg {
  Pool: new () => FakePoolLike;
}

export async function shadowedImportEqualsParam(api: FakeApi) {
  const constructed = new api.Client();
  const client = await pool.connect();
  await api();
  await api.send();
  await constructed.send();
  client.release();
}

export async function shadowedImportEqualsLocal() {
  const api = async () => {};
  const client = await pool.connect();
  await api();
  client.release();
}

export async function shadowedDefaultParam(defaultApi: () => Promise<void>) {
  const client = await pool.connect();
  await defaultApi();
  client.release();
}

export async function shadowedNamedParam(send: () => Promise<void>) {
  const client = await pool.connect();
  await send();
  client.release();
}

export async function shadowedNamespaceParam(nsApi: { send(): Promise<void> }) {
  const client = await pool.connect();
  await nsApi.send();
  client.release();
}

export async function shadowedGlobals(
  fetch: (url: string) => Promise<void>,
  globalThis: { fetch(url: string): Promise<void> },
) {
  const client = await pool.connect();
  await fetch("https://example.invalid");
  await globalThis.fetch("https://example.invalid");
  client.release();
}

export async function shadowedPgPool(pg: FakePg) {
  const pool = new pg.Pool();
  const client = await pool.connect();
  await api();
  client.release();
}

export async function shadowedNamedPool(Pool: new () => FakePoolLike) {
  const pool = new Pool();
  const client = await pool.connect();
  await api();
  client.release();
}

export async function useTopLevelImports() {
  const client = await pool.connect();
  client.release();
  await pg.Pool;
  await defaultApi();
  await send();
  await nsApi.send();
}
