import { describe as caption } from "./format";

export function Row({ entry, hint = "Details" }: {
  entry: { title: string | null }; hint?: string;
}) {
  return <button title={entry.title}>{entry.title ?? hint} {caption(entry.title)}</button>;
}
