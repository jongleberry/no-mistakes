// The `finally` release runs before the returned promise settles.
import { pool } from "./db";
import { notify, parse } from "./notify";

export async function returned(url: string) {
  const client = await pool.connect();
  try {
    return fetch(url);
  } finally {
    client.release();
  }
}

export async function chained(url: string) {
  const client = await pool.connect();
  try {
    return fetch(url).then(parse);
  } finally {
    client.release();
  }
}

export async function returnedHelper(url: string) {
  const client = await pool.connect();
  try {
    return notify(url);
  } finally {
    client.release();
  }
}

export async function combined(url: string, wanted: boolean) {
  const client = await pool.connect();
  try {
    return Promise.all([wanted ? fetch(url) : null]);
  } finally {
    client.release();
  }
}
