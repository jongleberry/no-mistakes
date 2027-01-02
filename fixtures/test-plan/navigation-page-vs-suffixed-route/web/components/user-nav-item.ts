import { userHref } from "../lib/user-href";
export function userNavItem(user: { id: string }) {
  return { href: userHref({ id: user.id }) };
}
