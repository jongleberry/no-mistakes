function buildUserPath(id: string, suffix = "") {
  return `/user/${id}${suffix}`;
}
export function userHref(user: { id: string }, tab?: string) {
  return buildUserPath(user.id, tab ? `/${tab}` : "");
}
