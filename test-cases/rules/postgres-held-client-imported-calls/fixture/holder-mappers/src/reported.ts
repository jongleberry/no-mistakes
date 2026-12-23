import { pool } from "./db";
import { loadOrder, notify } from "./notify";

const SELECT = "SELECT 1 FROM orders WHERE id = $1";

export async function inlineQuery(ids: string[]) {
  const client = await pool.connect();
  try {
    await Promise.all(ids.map((id) => pool.query(SELECT, [id])));
  } finally {
    client.release();
  }
}

export async function inlineFetch(urls: string[]) {
  const client = await pool.connect();
  try {
    await Promise.all(urls.map((url) => fetch(url)));
  } finally {
    client.release();
  }
}

export async function asyncQuery(ids: string[]) {
  const client = await pool.connect();
  try {
    await Promise.all(
      ids.map(async (id) => {
        const key = await client.query(SELECT, [id]);
        await pool.query(SELECT, [key]);
      }),
    );
  } finally {
    client.release();
  }
}

export async function asyncFetch(urls: string[]) {
  const client = await pool.connect();
  try {
    await Promise.allSettled(
      urls.map(async (url) => {
        await fetch(url);
      }),
    );
  } finally {
    client.release();
  }
}

export async function importedMapper(urls: string[]) {
  const client = await pool.connect();
  try {
    await Promise.all(urls.map(notify));
  } finally {
    client.release();
  }
}

export async function importedInsideMapper(ids: string[]) {
  const client = await pool.connect();
  try {
    await Promise.all(ids.map((id) => loadOrder(id)));
  } finally {
    client.release();
  }
}

export async function localMapper(ids: string[]) {
  const load = (id: string) => pool.query(SELECT, [id]);
  const client = await pool.connect();
  try {
    await Promise.all(ids.map(load));
  } finally {
    client.release();
  }
}

export async function connectInMapper(ids: string[]) {
  const client = await pool.connect();
  try {
    await Promise.all(
      ids.map(async (id) => {
        const other = await pool.connect();
        try {
          await other.query(SELECT, [id]);
        } finally {
          other.release();
        }
      }),
    );
  } finally {
    client.release();
  }
}

export async function filtered(ids: string[]) {
  const client = await pool.connect();
  try {
    await Promise.all(ids.filter(Boolean).map((id) => pool.query(SELECT, [id])));
  } finally {
    client.release();
  }
}

export async function arrayFrom(ids: Set<string>) {
  const client = await pool.connect();
  try {
    await Promise.all(Array.from(ids, (id) => pool.query(SELECT, [id])));
  } finally {
    client.release();
  }
}

export async function arrayLiteral(a: string, b: string) {
  const client = await pool.connect();
  try {
    await Promise.all([a, b].map((id) => pool.query(SELECT, [id])));
  } finally {
    client.release();
  }
}

export async function savedTasks(ids: string[]) {
  const client = await pool.connect();
  const tasks = ids.map((id) => pool.query(SELECT, [id]));
  await Promise.all(tasks);
  client.release();
}

export async function savedResult(ids: string[]) {
  const client = await pool.connect();
  const rows = await Promise.all(ids.map((id) => pool.query(SELECT, [id])));
  client.release();
  return rows;
}

export async function raceUntilFirst(urls: string[]) {
  const client = await pool.connect();
  try {
    await Promise.race(urls.map((url) => fetch(url)));
  } finally {
    client.release();
  }
}

export async function sameMapperTwice(first: string[], second: string[]) {
  const client = await pool.connect();
  try {
    await Promise.all(first.map(notify));
    await Promise.all(second.map(notify));
  } finally {
    client.release();
  }
}

async function loadPresent(ids: string[]) {
  return Promise.all(ids.filter(Boolean).map((id) => pool.query(SELECT, [id])));
}

export async function filteredInHelper(ids: string[]) {
  const client = await pool.connect();
  try {
    await loadPresent(ids);
  } finally {
    client.release();
  }
}

export async function filteredAfterInHelper(ids: string[]) {
  const client = await pool.connect();
  async function load() {
    await Promise.all(ids.map((id) => pool.query(SELECT, [id])).filter(Boolean));
  }
  try {
    await load();
  } finally {
    client.release();
  }
}

export async function filteredAfter(ids: string[]) {
  const client = await pool.connect();
  try {
    await Promise.all(ids.map((id) => pool.query(SELECT, [id])).filter(Boolean));
  } finally {
    client.release();
  }
}

export async function flattened(ids: string[]) {
  const client = await pool.connect();
  try {
    await Promise.all(ids.map((id) => [pool.query(SELECT, [id])]).flat());
  } finally {
    client.release();
  }
}

export async function joinedWithMore(urls: string[], more: Promise<Response>[]) {
  const client = await pool.connect();
  try {
    await Promise.all(urls.map((url) => fetch(url)).concat(more));
  } finally {
    client.release();
  }
}

export async function arrayFromFiltered(ids: Set<string>) {
  const client = await pool.connect();
  try {
    await Promise.all(Array.from(ids, (id) => pool.query(SELECT, [id])).filter(Boolean));
  } finally {
    client.release();
  }
}

export async function firstOfTwoMappers(ids: string[]) {
  const client = await pool.connect();
  try {
    await Promise.all(ids.map((id) => pool.query(SELECT, [id])).map((rows) => rows));
  } finally {
    client.release();
  }
}

export async function secondOfTwoMappers(ids: string[]) {
  const client = await pool.connect();
  try {
    await Promise.all(ids.map((id) => id.trim()).map((id) => pool.query(SELECT, [id])));
  } finally {
    client.release();
  }
}

// Two mappers on one line are one finding.
export async function bothMappers(ids: string[]) {
  const client = await pool.connect();
  try {
    await Promise.all(ids.map((id) => pool.query(SELECT, [id])).map((rows) => pool.query(SELECT, [rows])));
  } finally {
    client.release();
  }
}

async function loadTwice(ids: string[]) {
  return Promise.all(ids.map((id) => pool.query(SELECT, [id])).map((rows) => rows));
}

export async function twoMappersInHelper(ids: string[]) {
  const client = await pool.connect();
  try {
    await loadTwice(ids);
  } finally {
    client.release();
  }
}
