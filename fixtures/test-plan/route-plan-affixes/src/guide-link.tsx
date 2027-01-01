import { guideHref } from "./guide";

export function GuideLink({ id }: { id: string }) {
  return <a href={guideHref(id)}>Guide</a>;
}
