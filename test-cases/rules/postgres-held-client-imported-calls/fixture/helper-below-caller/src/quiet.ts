import { pool } from "./db";

type Send = (url: string) => Promise<void>;

export async function localWorkOnly(url: string) {
  const client = await pool.connect();
  await trimBelow(url);
  client.release();
}

export async function parameterShadow(url: string, send: Send) {
  const client = await pool.connect();
  await send(url);
  client.release();
}

export async function destructuredShadow(url: string, { send }: { send: Send }) {
  const client = await pool.connect();
  await send(url);
  client.release();
}

export async function localShadow(url: string) {
  const send = async (_url: string) => {};
  const client = await pool.connect();
  await send(url);
  client.release();
}

export async function laterLocalShadow(url: string) {
  const client = await pool.connect();
  // Fails at run time: the local `send` is not initialized yet.
  await send(url);
  client.release();
  const send = async (_url: string) => {};
}

export async function blockShadow(url: string) {
  const client = await pool.connect();
  {
    const send = async (_url: string) => {};
    await send(url);
  }
  client.release();
}

export async function closureShadow(url: string, send: Send) {
  const client = await pool.connect();
  const run = async () => {
    await send(url);
  };
  await run();
  client.release();
}

const moduleClient = await pool.connect();
// Fails at run time: `calledEarly` is not initialized yet.
await calledEarly("https://example.invalid/early");
moduleClient.release();

const calledEarly = async (url: string) => {
  await fetch(url);
};

const trimBelow = async (url: string) => url.trim();

const send = async (url: string) => {
  await fetch(url);
};
