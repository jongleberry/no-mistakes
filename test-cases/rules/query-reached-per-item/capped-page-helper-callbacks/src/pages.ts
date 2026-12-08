declare function read(value: unknown): Promise<any>;

interface Chunk {
  rows: string[];
  next?: string;
}

// Capped cursor loop: each callback call reads the next page, at most
// `maximum` pages per invocation.
export async function runCappedPages(
  maximum: number,
  fn: (token?: string) => Promise<Chunk>,
) {
  let token: string | undefined;
  for (let attempt = 0; attempt < maximum; attempt++) {
    const chunk = await fn(token);
    token = chunk.next;
    if (!token) break;
  }
}

// The same loop reading directly stays exempt.
export async function directCappedPages(maximum: number) {
  let token: string | undefined;
  for (let attempt = 0; attempt < maximum; attempt++) {
    const chunk = await read({ from: token });
    token = chunk.next;
    if (!token) break;
  }
}

// An open-ended per-item loop still reports.
export async function runPerItem(ids: string[], fn: (id: string) => Promise<void>) {
  for (const id of ids) {
    await fn(id);
  }
}

export async function sweepCapped() {
  await runCappedPages(10, (token) => read({ from: token }));
}

export async function sweepPerItem(ids: string[]) {
  await runPerItem(ids, (id) => read({ id }));
}
