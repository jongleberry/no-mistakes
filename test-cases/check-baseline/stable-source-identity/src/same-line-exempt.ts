import { execute } from '@example/db';

export function runSameLine(first: string, second: string) {
  // no-mistakes-unanalyzable: first call only
  execute(first); execute(second);
  execute(first); execute(second); // no-mistakes-unanalyzable: second call only
}
