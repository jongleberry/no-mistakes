import { Field, Markdown } from "@acme/ui";
import { JsonLd } from "@acme/seo";

export function IssueViolations({ text }: { text: string }) {
  return (
    <>
      <main />
      <main>paired main</main>
      <input />
      <input></input>
      <script type="application/ld+json">{}</script>
      <script type="application/ld+json" />
      <Markdown source={text} />
      <Markdown source={text}>paired markdown</Markdown>
    </>
  );
}

export function CleanTwins({ text }: { text: string }) {
  return (
    <>
      <section />
      <section>paired section</section>
      <Field />
      <Field>paired field</Field>
      <JsonLd data={{}} />
      <script type="text/javascript">{}</script>
      <Markdown source={text} lang="en" />
      <Markdown source={text} lang="en">
        paired markdown
      </Markdown>
    </>
  );
}
