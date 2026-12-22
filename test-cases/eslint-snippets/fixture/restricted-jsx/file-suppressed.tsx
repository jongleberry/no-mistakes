// no-mistakes-disable-file restricted-jsx -- synthetic file suppression check
import { Markdown } from "@acme/ui";

export function FileSuppressed({ text }: { text: string }) {
  return (
    <>
      <main />
      <Markdown source={text} />
    </>
  );
}
