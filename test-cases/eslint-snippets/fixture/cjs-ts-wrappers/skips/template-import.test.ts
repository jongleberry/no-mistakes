const { test: run } = await import((`vitest` as string));
run.skip("case", () => {});
