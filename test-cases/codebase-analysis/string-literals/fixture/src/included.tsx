import { t } from "./i18n";

export const labels = { "nav.home": "Home", ["nav.about"]: "About", [`nav.help`]: "Help" };
export const routes = { home: "nav.home" as const } satisfies Record<string, unknown>;

export enum Key {
  Title = "settings.title",
  "settings.body" = "body",
}

export function Menu({ label = "common.menu", ...props }) {
  const { "data-id": id = `common.id` } = props;
  return (
    <nav aria-label="common.nav &amp; &#x41;&#66; &bogus; R&D \n" data-empty="">
      <a href={"/home"}>nav.text is JSX text, not a literal</a>
      {t(label, "common.fallback")}
      {id}
    </nav>
  );
}

export class Page {
  "page.title" = "common.page";
  "page.render"() {
    return labels["nav.home"];
  }
}
