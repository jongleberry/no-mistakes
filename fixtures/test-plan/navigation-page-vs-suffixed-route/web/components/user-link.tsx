import { userHref } from "../lib/user-href";
export function UserLink({ user, tab }: { user: { id: string }; tab?: string }) {
  return <a href={userHref(user, tab)}>User</a>;
}
