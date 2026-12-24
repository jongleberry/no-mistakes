import type { Socket } from "node:net";
import type { Redis } from "ioredis";
import type { Client, PoolClient } from "pg";
import type { Pool } from "generic-pool";
import type { Pool as PassedOn } from "./other-pool";

export async function socket(target: Socket, url: string) {
  const connection = await target.connect();
  try {
    await fetch(url);
  } finally {
    connection.release();
  }
}

export async function redis(target: Redis, url: string) {
  const connection = await target.connect();
  try {
    await fetch(url);
  } finally {
    connection.release();
  }
}

export async function client(target: Client, url: string) {
  const connection = await target.connect();
  try {
    await fetch(url);
  } finally {
    connection.release();
  }
}

export async function poolClient(target: PoolClient, url: string) {
  const connection = await target.connect();
  try {
    await fetch(url);
  } finally {
    connection.release();
  }
}

export async function otherPackage(target: Pool, url: string) {
  const connection = await target.connect();
  try {
    await fetch(url);
  } finally {
    connection.release();
  }
}

export async function otherReExport(target: PassedOn, url: string) {
  const connection = await target.connect();
  try {
    await fetch(url);
  } finally {
    connection.release();
  }
}

export async function anyType(target: any, url: string) {
  const connection = await target.connect();
  try {
    await fetch(url);
  } finally {
    connection.release();
  }
}

export async function noAnnotation(target, url: string) {
  const connection = await target.connect();
  try {
    await fetch(url);
  } finally {
    connection.release();
  }
}
