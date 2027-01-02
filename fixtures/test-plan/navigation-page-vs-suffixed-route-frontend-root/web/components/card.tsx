export function Card({ slug }: { slug: string }) {
  return <a href={`/article/${slug}`}>Article</a>;
}
