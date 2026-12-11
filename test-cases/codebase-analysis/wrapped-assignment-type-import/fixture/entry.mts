const state = { value: 0 };

export function assign(next: number) {
  (state.value as import('./types.mts').Value) = next;
}
