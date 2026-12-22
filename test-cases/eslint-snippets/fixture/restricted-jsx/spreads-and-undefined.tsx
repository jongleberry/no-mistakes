import { Markdown } from "@acme/ui";

const MISSING_LANG = undefined;

export function SpreadAndUndefinedCases({
  text,
  locale,
  props,
}: {
  text: string;
  locale: string;
  props: Record<string, unknown>;
}) {
  return (
    <>
      <Markdown source={text} />
      <Markdown source={text} lang={undefined} />
      <Markdown source={text} lang={void 0} />
      <Markdown source={text} lang={undefined as unknown as string} />
      <Markdown source={text} lang={MISSING_LANG} />
      <Markdown source={text} lang="en" lang={undefined} />
      <Markdown {...props} lang={undefined} />
      <Markdown {...props} />
      <Markdown lang="en" {...props} />
      <Markdown lang={undefined} {...props} />

      <Markdown source={text} lang="en" />
      <Markdown source={text} lang />
      <Markdown source={text} lang={locale} />
      <Markdown source={text} lang={null} />
      <Markdown source={text} lang="" />
      <Markdown source={text} lang={undefined} lang="en" />
      <Markdown {...props} lang="en" />
    </>
  );
}

export function ShadowedUndefined(undefined: string, text: string) {
  return <Markdown source={text} lang={undefined} />;
}
