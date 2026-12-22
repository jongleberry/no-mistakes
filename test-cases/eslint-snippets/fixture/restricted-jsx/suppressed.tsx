import { Markdown } from "@acme/ui";

export function Suppressed({ text }: { text: string }) {
  return (
    <>
      {/* no-mistakes-disable-next-line restricted-jsx */}
      <main />
      {/* no-mistakes-disable-next-line no-mistakes/restricted-jsx -- layout demo */}
      <Markdown source={text} />
      <input /> {/* no-mistakes-disable-line restricted-jsx */}
      <main />
    </>
  );
}
