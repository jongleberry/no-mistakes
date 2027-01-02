export function ExplicitMdLink({ slug }: { slug: string }) {
  return <a href={`/article/${slug}.md`}>Markdown</a>;
}
