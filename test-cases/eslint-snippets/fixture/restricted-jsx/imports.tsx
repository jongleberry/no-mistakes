import DefaultMarkdown, {
  Alert,
  Markdown,
  Markdown as Doc,
  "Markdown" as QuotedDoc,
  Other,
  default as NamedDefaultMarkdown,
} from "@acme/ui";
import * as UI from "@acme/ui";
import * as ui from "@acme/ui";
import { Markdown as OtherMarkdown } from "@other/ui";
import type { Markdown as TypeOnlyMarkdown } from "@acme/ui";
import LegacyNs = require("@acme/legacy");
import DefaultEq = require("@acme/ui");

type Markdown = string;

const CjsUi = require("@acme/ui");
const { Markdown: CjsDoc } = require("@acme/ui");
const CjsDirect = require("@acme/ui").Markdown;
const CjsDefault = require("@acme/ui");

const AliasDoc = Markdown;
const MemberAlias = UI.Markdown;
const { Markdown: DestructuredDoc } = UI;
const NsAlias = UI;

function LocalMarkdown({ source }: { source: string }) {
  return <p>{source}</p>;
}

let MutableDoc = Markdown;
MutableDoc = LocalMarkdown;
const { Markdown: DefaultedDoc = LocalMarkdown } = UI;
const [ArrayDoc] = [LocalMarkdown];

export function ImportViolations({ text }: { text: string }) {
  return (
    <>
      <Markdown source={text} />
      <Doc source={text} />
      <QuotedDoc source={text} />
      <DefaultMarkdown source={text} />
      <NamedDefaultMarkdown source={text} />
      <UI.Markdown source={text} />
      <UI.default source={text} />
      <ui.Markdown source={text} />
      <LegacyNs.LegacyBanner />
      <DefaultEq source={text} />
      <CjsUi.Markdown source={text} />
      <CjsDoc source={text} />
      <CjsDirect source={text} />
      <CjsDefault source={text} />
      <AliasDoc source={text} />
      <MemberAlias source={text} />
      <DestructuredDoc source={text} />
      <NsAlias.Markdown source={text} />
      <Alert tone="raw" />
    </>
  );
}

export function ImportCleanTwins({ text }: { text: string }) {
  function Markdown({ source }: { source: string }) {
    return <p>{source}</p>;
  }
  const FakeUi = { Markdown: LocalMarkdown };
  const _typed: TypeOnlyMarkdown | null = null;
  const _localType: Markdown = text;
  void _typed;
  void _localType;

  return (
    <>
      <Markdown source={text} />
      <LocalMarkdown source={text} />
      <OtherMarkdown source={text} />
      <Other source={text} />
      <UI.Other source={text} />
      <FakeUi.Markdown source={text} />
      <DefaultMarkdown.Sub source={text} />
      <AliasDoc.Sub source={text} />
      <UI.Nested.Markdown source={text} />
      <CjsUi.Nested.Markdown source={text} />
      <MutableDoc source={text} />
      <DefaultedDoc source={text} />
      <ArrayDoc source={text} />
      <Doc source={text} lang="en" />
      <DefaultMarkdown source={text} lang="en" />
      <UI.Markdown source={text} lang="en" />
      <Alert tone="info" />
    </>
  );
}

export function ShadowedParam({
  Markdown,
  text,
}: {
  Markdown: typeof LocalMarkdown;
  text: string;
}) {
  return <Markdown source={text} />;
}
