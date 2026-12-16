import { pool } from "./db";

export async function replaced(replacement, url) {
  let client = await pool.connect();
  async function finish() {
    client = replacement;
    client.release();
    await fetch(url);
  }
  await finish();
}

export async function released(replacement, url) {
  let client = await pool.connect();
  async function finish() {
    client.release();
    client = replacement;
    await fetch(url);
  }
  await finish();
}

export async function changed(flag, other) {
  let client = await pool.connect();
  async function finish() {
    if (flag) client = other;
    client.release();
    await pool.query("select 1");
  }
  await finish();
}

export async function unrelated(other, url) {
  let client = await pool.connect();
  function replace() {
    client = other;
  }
  async function finish() {
    client.label = "done";
    client.release();
    await fetch(url);
  }
  await finish();
}

export async function passed(other, url) {
  const client = await pool.connect();
  async function finish(value) {
    value = other;
    value.release();
    await fetch(url);
  }
  await finish(client);
}

export async function destructured(other, url) {
  let client = await pool.connect();
  async function finish() {
    [client] = other;
    client.release();
    await fetch(url);
  }
  await finish();
}

export async function aliasAfter(url, other) {
  let client = await pool.connect();
  async function finish() {
    client.release();
    client = other;
    client = null;
    await fetch(url);
  }
  await finish();
}

export async function bothReleased(discard, url) {
  let client = await pool.connect();
  async function finish() {
    if (discard) {
      client.release(true);
      client = null;
    } else {
      client.release();
    }
    await fetch(url);
  }
  await finish();
}

export async function oneReplaced(discard, other, url) {
  let client = await pool.connect();
  async function finish() {
    if (discard) {
      client.release(true);
      client = null;
    } else {
      client = other;
      client.release();
    }
    await fetch(url);
  }
  await finish();
}

export async function rejected(other, url) {
  let client = await pool.connect();
  async function finish() {
    try {
      try {
        await client.query("select 1");
        client.release();
      } finally {
        client = other;
      }
    } catch {
      client.release();
    }
    await fetch(url);
  }
  await finish();
}

export async function caught(other, url) {
  let client = await pool.connect();
  async function finish() {
    try {
      await client.query("select 2");
      client.release();
    } catch {
      client.release();
    } finally {
      client = other;
    }
    await fetch(url);
  }
  await finish();
}

export async function flags(discard, url) {
  const client = await pool.connect();
  async function finish() {
    try {
      const safe = true;
      if (safe) client.release(true);
      else client.release();
    } finally {
      await fetch(url);
    }
  }
  await finish();
}

export async function condition(check, url) {
  const client = await pool.connect();
  async function finish() {
    try {
      if (check()) client.release(true);
      else client.release();
    } finally {
      await fetch(url);
    }
  }
  await finish();
}

export async function disposable(discard, url) {
  const client = await pool.connect();
  async function finish() {
    try {
      using resource = discard;
      if (discard) client.release(true);
      else client.release();
    } finally {
      await fetch(url);
    }
  }
  await finish();
}

export async function shadowedFlag(discard, url) {
  const client = await pool.connect();
  async function finish() {
    try {
      const safe = discard;
      let discard = true;
      if (discard) client.release(true);
      else client.release();
    } finally {
      await fetch(url);
    }
  }
  await finish();
}

export async function negatedFlag(discard, url) {
  const client = await pool.connect();
  async function finish() {
    try {
      if (!discard) client.release();
      else client.release(true);
    } finally {
      await fetch(url);
    }
  }
  await finish();
}

export async function negatedCall(check, url) {
  const client = await pool.connect();
  async function finish() {
    try {
      if (!check()) client.release();
      else client.release(true);
    } finally {
      await fetch(url);
    }
  }
  await finish();
}

export async function initializedShadow(discard, url) {
  const client = await pool.connect();
  async function finish() {
    try {
      let discard = true;
      if (discard) client.release(true);
      else client.release();
    } finally {
      await fetch(url);
    }
  }
  await finish();
}

export async function throwingInitializer(makeFlag, url) {
  const client = await pool.connect();
  async function finish() {
    try {
      let flag = makeFlag();
      if (flag) client.release(true);
      else client.release();
    } finally {
      await fetch(url);
    }
  }
  await finish();
}

export async function switchArms(which, url) {
  const client = await pool.connect();
  async function finish() {
    try {
      switch (which) {
        case 1:
          let flag = true;
          client.release();
          break;
        case 2:
          if (flag) client.release(true);
          else client.release();
          break;
        default:
          client.release();
      }
    } finally {
      await fetch(url);
    }
  }
  await finish();
}

export async function throwingClass(disabled, url) {
  const client = await pool.connect();
  async function finish() {
    try {
      class Mode {
        static {
          if (disabled) throw new Error("disabled");
        }
      }
      if (Mode) client.release(true);
      else client.release();
    } finally {
      await fetch(url);
    }
  }
  await finish();
}

export async function destructuredCatch(cancelled, url) {
  const client = await pool.connect();
  async function finish() {
    try {
      try {
        if (cancelled) throw null;
        client.release();
      } catch ({ message }) {
        const safe = true;
        if (safe) client.release(true);
        else client.release();
      }
    } finally {
      await fetch(url);
    }
  }
  await finish();
}

export async function staticLiteralClass(url) {
  const client = await pool.connect();
  async function finish() {
    try {
      class Mode {
        static readonly version = 1;
      }
      if (Mode) client.release(true);
      else client.release();
    } finally {
      await fetch(url);
    }
  }
  await finish();
}

export async function returningBranch(early, other, url) {
  let client = await pool.connect();
  async function finish() {
    if (early) {
      client = other;
      return;
    }
    client.release();
    await fetch(url);
  }
  await finish();
}

export async function fallthroughBranch(early, other, url) {
  let client = await pool.connect();
  async function finish() {
    if (early) {
      client = other;
    }
    client.release();
    await fetch(url);
  }
  await finish();
}

export async function returningInTry(early, other, url) {
  let client = await pool.connect();
  async function finish() {
    try {
      if (early) {
        client = other;
        return;
      }
    } finally {
      client.release();
    }
    await fetch(url);
  }
  await finish();
}

export async function returningRelease(early, other, url) {
  let client = await pool.connect();
  async function finish() {
    if (early) {
      client = other;
      client.release();
      await fetch(url);
      return;
    }
    client.release();
  }
  await finish();
}

export async function breakingReturn(items, other, url) {
  let client = await pool.connect();
  async function finish() {
    for (const item of items) {
      if (item) {
        client = other;
        if (item.skip) break;
        return;
      }
    }
    client.release();
    await fetch(url);
  }
  await finish();
}

export async function returningBranchAfterRelease(cancelled, early, other, url) {
  let client = await pool.connect();
  async function finish() {
    if (cancelled) {
      client.release();
      return;
    }
    if (early) {
      client = other;
      return;
    }
    client.release();
    await fetch(url);
  }
  await finish();
}

export async function breakingBeforeWrite(items, other, url) {
  let client = await pool.connect();
  async function finish() {
    for (const item of items) {
      if (item) {
        if (item.skip) break;
        client = other;
        return;
      }
    }
    client.release();
    await fetch(url);
  }
  await finish();
}

export async function finalizerWriteAfterBreakLeak(items, other, url) {
  let client = await pool.connect();
  async function finish() {
    for (const item of items) {
      if (item) {
        if (item.skip) {
          try {
            break;
          } finally {
            client = other;
          }
        }
        return;
      }
    }
    client.release();
    await fetch(url);
  }
  await finish();
}

export async function finalizerWriteAfterBreakControl(items, other, url) {
  let client = await pool.connect();
  async function finish() {
    for (const item of items) {
      if (item) {
        if (item.skip) {
          try {
            break;
          } finally {
            noop();
          }
        }
        client = other;
        return;
      }
    }
    client.release();
    await fetch(url);
  }
  await finish();
}

export async function nestedArrayWrite(replacement) {
  let client = await pool.connect();
  const [, [alias]] = [(client = replacement), [client]];
  alias.release();
  await pool.query("select 3");
}

export async function nestedArrayAssignmentWrite(replacement) {
  let client = await pool.connect();
  let alias;
  [, [alias]] = [(client = replacement), [client]];
  alias.release();
  await pool.query("select 4");
}

export async function directArrayWrite(replacement) {
  let client = await pool.connect();
  const [alias] = [(client = replacement)];
  alias.release();
  await pool.query("select 5");
}

export async function directArrayAssignmentWrite(replacement) {
  let client = await pool.connect();
  let alias;
  [alias] = [(client = replacement)];
  alias.release();
  await pool.query("select 6");
}

export async function loopConditionGuard(url) {
  const client = await pool.connect();
  async function finish() {
    try {
      let ready = true;
      while (ready) {
        client.release();
        ready = false;
      }
    } finally {
      await fetch(url);
    }
  }
  await finish();
}

export async function loopClientConditionGuard(url) {
  const client = await pool.connect();
  async function finish() {
    try {
      while (client) {
        client.release();
        break;
      }
    } finally {
      await fetch(url);
    }
  }
  await finish();
}
