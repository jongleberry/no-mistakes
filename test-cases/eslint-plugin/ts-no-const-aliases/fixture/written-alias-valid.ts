let pending: string[] = [];

export function flush(send: (batch: string[]) => void) {
  const batch = pending;
  pending = [];
  send(batch);
}

export function ancestors(node: { parent: unknown } | null, visit: (value: unknown) => void) {
  while (node) {
    const current = node;
    node = node.parent as typeof node;
    visit(current);
  }
}

export function swap(left: number, right: number) {
  const previous = left;
  left = right;
  right = previous;
  return [left, right];
}

export function restore(value: string, run: () => void) {
  const saved = value;
  try {
    value = "temporary";
    run();
  } finally {
    value = saved;
  }
}

export function perIteration(callbacks: Array<() => number>) {
  for (let counter = 0; counter < 3; counter++) {
    const index = counter;
    callbacks.push(() => index);
  }
}
