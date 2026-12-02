import { write as execute, read } from "@example/db";
import { clearExpired, expired as importedExpired, write as unrelated } from "@example/other";

async function drain() {
  for (;;) {
    const { rowCount: changed } = await execute(jobBatch);
    if (!changed) break;
  }
  while (true) {
    const result = await execute(jobBatch);
    if (result.rowCount === 0) {
      break;
    }
  }
  do {
    const { rows } = await read(jobBatch);
    if (0 === rows.length) break;
  } while (true);
  while (true) {
    const result = await read(jobBatch);
    if (!result.rows.length) break;
  }
}

async function bounded(deadline: number) {
  for (let batch = 0; batch < 10; batch += 1) {
    const { rowCount } = await execute(jobBatch);
    if (!rowCount) break;
  }
  while (true) {
    if (Date.now() >= deadline) break;
    const { rowCount } = await execute(jobBatch);
    if (!rowCount) break;
  }
  while (true) {
    const { rowCount } = await unrelated(jobBatch);
    if (!rowCount) break;
  }
  // no-mistakes-disable-next-line no-unbounded-drain-loop
  while (true) {
    const { rowCount } = await execute(jobBatch);
    if (!rowCount) break;
  }
}

declare const moduleName: string;
const dynamic = require(moduleName);

while (true) {
  const { rowCount } = await dynamic.write(jobBatch);
  if (!rowCount) break;
}

async function unrelatedExit() {
  for (;;) {
    const { rowCount, rows } = await execute(jobBatch);
    if (rowCount > 10) break;
    if (!rows.size) break;
  }
  while (true) {
    const { rowCount } = await execute(jobBatch);
    function finish() {
      return rowCount;
    }
    if (0 === rowCount) break;
  }
  while (true) {
    const { rowCount } = execute(jobBatch);
    if (rowCount === 0) break;
  }
  while (true) {
    const result = await execute(jobBatch);
    if (!result.items.length) break;
  }
  while (true) {
    let { rowCount } = await execute(jobBatch);
    if (!rowCount) break;
  }
  while (true) break;
}

async function controlFlowExits(skip: boolean) {
  for (;;) {
    const { rowCount } = await execute(jobBatch);
    switch (rowCount) {
      case 1:
        break;
    }
    for (const job of [jobBatch]) {
      if (job) break;
    }
    inner: {
      if (skip) break inner;
    }
    try {
      if (skip) throw new Error("retry");
    } catch {}
    if (!rowCount) break;
  }
  outer: for (;;) {
    const { rowCount } = await execute(jobBatch);
    switch (rowCount) {
      case 1:
        break outer;
    }
    if (!rowCount) break;
  }
  for (;;) {
    const { rowCount } = await execute(jobBatch);
    try {
      if (skip) throw new Error("retry");
    } catch {
      throw new Error("stop");
    }
    if (!rowCount) break;
  }
  for (;;) {
    const { rowCount } = await execute(jobBatch);
    if (skip) return;
    if (!rowCount) break;
  }
}

async function reviewFollowUps(deadline: number) {
  for (;;) {
    const { rowCount } = await execute(jobBatch);
    if (!rowCount) break;
    else processBatch();
  }
  for (;;) {
    const first = await execute(jobBatch);
    const second = await read(jobBatch);
    if (!first.rowCount) break;
    if (!second.rowCount) break;
  }
  for (;;) {
    const { rowCount } = await execute(jobBatch);
    if (!rowCount) break;
    try {
      if (Date.now() >= deadline) break;
    } finally {
      continue;
    }
  }
  for (;;) {
    const { rowCount } = await execute(jobBatch);
    if (!rowCount) break;
    try {
      if (Date.now() >= deadline) break;
    } finally {
      cleanup();
    }
  }
  self: for (;;) {
    const { rowCount } = await execute(jobBatch);
    if (!rowCount) break;
    continue self;
  }
  outer: for (let batch = 0; batch < 10; batch += 1) {
    while (true) {
      const { rowCount } = await execute(jobBatch);
      if (!rowCount) break;
      continue outer;
    }
  }
  for (;;) {
    const { rowCount } = await execute(jobBatch);
    if (rowCount == 0) break;
  }
  for (;;) {
    const { rowCount } = await execute(jobBatch);
    if (!rowCount) break;
    const expired = Date.now() >= deadline;
    try {
      if (expired) break;
    } finally {
      if (!expired) continue;
    }
  }
  while (true) {
    const first = await dynamic.write(jobBatch);
    const second = await execute(jobBatch);
    if (!first.rowCount) break;
    if (!second.rowCount) break;
  }
  for (;;) {
    const { rowCount } = await execute(jobBatch);
    if (!rowCount) {
      cleanup();
      break;
    }
  }
}

async function issue5145FollowUps(deadline: number, skip: boolean) {
  for (;;) {
    const { rowCount } = await execute(jobBatch);
    if (!rowCount) break;
    const expired = Date.now() >= deadline;
    try {
      if (expired) break;
    } finally {
      if (expired) continue;
    }
  }
  for (;;) {
    const { rowCount } = await execute(jobBatch);
    if (!rowCount) break;
    const active = Date.now() < deadline;
    try {
      if (active) {
        processBatch();
      } else {
        break;
      }
    } finally {
      if (active) {
        cleanup();
      } else {
        continue;
      }
    }
  }
  for (;;) {
    const { rowCount } = await execute(jobBatch);
    if (!rowCount) break;
    try {
      if (Date.now() >= deadline) break;
    } finally {
      if (skip) continue;
      else continue;
    }
  }
  for (;;) {
    const { rowCount } = await execute(jobBatch);
    if (!rowCount) break;
    try {
      if (Date.now() >= deadline) break;
    } finally {
      if (skip) continue;
    }
  }
  for (;;) {
    const { rowCount } = await execute(jobBatch);
    if (!rowCount) break;
    let expired = Date.now() >= deadline;
    try {
      if (expired) {
        expired = false;
        break;
      }
    } finally {
      if (expired) continue;
    }
  }
  for (;;) {
    const { rowCount } = await execute(jobBatch);
    if (!rowCount) break;
    try {
      if (globalExpired) break;
    } finally {
      if (globalExpired) continue;
    }
  }
  outer: for (let batch = 0; batch < 10; batch += 1) {
    for (;;) {
      const { rowCount } = await execute(jobBatch);
      if (!rowCount) break;
      try {
        if (Date.now() >= deadline) break;
      } finally {
        continue outer;
      }
    }
  }
  for (;;) {
    const first = await execute(jobBatch);
    const second = await read(jobBatch);
    if (!first.rowCount) break;
    if (!second.rowCount) return;
  }
  for (;;) {
    const { rowCount } = await execute(jobBatch);
    if (!rowCount) return;
  }
  for (let batch = 0; batch < 10; batch += 1) {
    const first = await execute(jobBatch);
    const second = await read(jobBatch);
    if (!first.rowCount) break;
    if (!second.rowCount) return;
  }
  for (;;) {
    if (Date.now() >= deadline) break;
    const first = await execute(jobBatch);
    const second = await read(jobBatch);
    if (!first.rowCount) break;
    if (!second.rowCount) return;
  }
  drain: for (;;) {
    const { rowCount } = await execute(jobBatch);
    if (!rowCount) break drain;
  }
  outer: {
    for (;;) {
      const { rowCount } = await execute(jobBatch);
      if (!rowCount) break outer;
    }
  }
  for (;;) {
    const { rowCount } = await execute(jobBatch);
    inner: {
      if (!rowCount) break inner;
    }
  }
  for (;;) {
    const { rowCount } = await execute(jobBatch);
    if (!rowCount) {
      inner: {
        break inner;
      }
    }
  }
  drain: for (;;) {
    if (Date.now() >= deadline) break drain;
    const { rowCount } = await execute(jobBatch);
    if (!rowCount) break drain;
  }
  for (;;) {
    if (skip) {
      const result = await execute(jobBatch);
      if (!result.rowCount) break;
    }
  }
  for (;;) {
    let result = await execute(jobBatch);
    if (!result.rowCount) break;
  }
  for (;;) {
    const { rowCount } = await execute(jobBatch);
    if (!rowCount) break;
    try {
      if (importedExpired) {
        clearExpired();
        break;
      }
    } finally {
      if (importedExpired) continue;
    }
  }
  for (;;) {
    const { rowCount } = await execute(jobBatch);
    if (!rowCount) break;
    try {
      if (!hoistedActive) break;
    } finally {
      var hoistedActive = true;
      if (!hoistedActive) continue;
    }
  }
}

async function negatedFinalizerGuards(deadline: number) {
  for (;;) {
    const { rowCount } = await execute(jobBatch);
    if (!rowCount) break;
    const active = Date.now() < deadline;
    try {
      if (!active) break;
    } finally {
      if (!active) continue;
    }
  }
  for (;;) {
    const { rowCount } = await execute(jobBatch);
    if (!rowCount) break;
    const active = Date.now() < deadline;
    try {
      if (!active) break;
    } finally {
      if (active) continue;
    }
  }
}
