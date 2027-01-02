export function fetchArticle(slug: string) {
  return fetch(`/article/${slug}`);
}
