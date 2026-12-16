import { pool } from "./db";

export async function correlatedRelease(x: boolean) {
  const client = await pool.connect();
  let a = client;
  let b = client;
  if (x) {
    a = null;
  } else {
    b = null;
  }
  if (x) {
    b.release();
  } else {
    a.release();
  }
  await fetch("https://example.invalid/released");
}

export async function leakingPath(x: boolean) {
  const client = await pool.connect();
  let a = client;
  let b = client;
  if (x) {
    a = null;
  } else {
    b = null;
  }
  if (x) {
    b.release();
  }
  await fetch("https://example.invalid/leaked");
}

export async function reassignedCondition(x: boolean) {
  const client = await pool.connect();
  let a = client;
  let b = client;
  if (x) {
    a = null;
  } else {
    b = null;
  }
  x = !x;
  if (x) {
    b.release();
  } else {
    a.release();
  }
  await fetch("https://example.invalid/reassigned");
}

export async function shadowedWriteControl(x: boolean) {
  const client = await pool.connect();
  let a = client;
  let b = client;
  if (x) {
    a = null;
  } else {
    b = null;
  }
  {
    let a;
  }
  if (x) {
    client.release();
  } else {
    a.release();
  }
  await fetch("https://example.invalid/shadowed-control");
}

export async function shadowedKeyControl(x: boolean) {
  const client = await pool.connect();
  let a = client;
  let b = client;
  if (x) {
    a = null;
  } else {
    b = null;
  }
  {
    let x = false;
  }
  if (x) {
    client.release();
  } else {
    a.release();
  }
  await fetch("https://example.invalid/shadowed-key-control");
}

export async function shadowedWriteLeak(x: boolean) {
  const client = await pool.connect();
  let a = client;
  let b = client;
  if (x) {
    a = null;
  } else {
    b = null;
  }
  {
    let a;
    x = !x;
  }
  if (x) {
    client.release();
  } else {
    a.release();
  }
  await fetch("https://example.invalid/shadowed-leak");
}

export async function whileTestControl(x: boolean) {
  const client = await pool.connect();
  let a = client;
  let b = client;
  if (x) {
    a = null;
  } else {
    b = null;
  }
  while (x && false) {
  }
  if (x) {
    client.release();
  } else {
    a.release();
  }
  await fetch("https://example.invalid/while-control");
}

export async function whileTestWriteLeak(x: boolean) {
  const client = await pool.connect();
  let a = client;
  let b = client;
  if (x) {
    a = null;
  } else {
    b = null;
  }
  while ((x = !x) && false) {
  }
  if (x) {
    client.release();
  } else {
    a.release();
  }
  await fetch("https://example.invalid/while-leak");
}

export async function releaseArgumentControl(x: boolean, other) {
  const client = await pool.connect();
  let a = client;
  let b = client;
  if (x) {
    a = null;
  } else {
    b = null;
  }
  other.release();
  if (x) {
    client.release();
  } else {
    a.release();
  }
  await fetch("https://example.invalid/release-argument-control");
}

export async function releaseArgumentWriteLeak(x: boolean, other) {
  const client = await pool.connect();
  let a = client;
  let b = client;
  if (x) {
    a = null;
  } else {
    b = null;
  }
  other.release((x = !x));
  if (x) {
    client.release();
  } else {
    a.release();
  }
  await fetch("https://example.invalid/release-argument-leak");
}
