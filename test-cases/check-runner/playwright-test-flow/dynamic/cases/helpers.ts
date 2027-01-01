export async function fallback(page, options?) {
  const run = options?.run ?? (await import("./actions")).enter;
  await run(page);
}

export async function destructure(page) {
  const { enter: run } = await import("./barrel");
  await run(page);
}

export async function omitted(page, run?) {
  const start = run ?? (await import("./actions")).enter;
  await start(page);
}
