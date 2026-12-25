import { pool } from "./db";
import { notConfigured, withFallback } from "./reassigning-tx";

export async function caller(url: string) {
  await withFallback(pool, async () => {
    await fetch(url);
  });
}

// `notConfigured` holds no callback for its callers, so the call is reported inside it.
export async function otherCaller(url: string) {
  await notConfigured(pool, async () => {
    await fetch(url);
  });
}
