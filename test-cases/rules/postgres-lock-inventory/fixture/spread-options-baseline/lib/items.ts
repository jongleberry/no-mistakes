export async function runWith(id: string, options: any, run: any) {
  await run(id, options);
}

export async function runNested(id: string, input: any, run: any) {
  await run(id, input.queryOptions);
}
