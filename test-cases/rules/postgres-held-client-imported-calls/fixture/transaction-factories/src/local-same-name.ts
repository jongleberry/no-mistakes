async function beginTransaction() {
  return {
    commit: async () => {},
    [Symbol.asyncDispose]: async () => {},
  };
}

export async function unconfiguredLocalSameName(url: string) {
  await using query = await beginTransaction();
  await fetch(url);
  await query.commit();
}
