async function load(flag) {
  await first(flag ? "a" : "b");
  await second();
}
async function guarded(params, route) {
  let user;
  await start();
  const admin = await requireAdmin();
  await read();
  user = await auth.requireAdmin();
  await again();
  await params;
  await more();
  const slug = await route.slug;
  await translations();
  await settings();
  return [admin, user, slug];
}
async function computed() {
  await factory()();
  await auth["requireAdmin"]();
  await read();
}
