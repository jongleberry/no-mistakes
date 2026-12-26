import { withSession } from "../lib/with-session";

function AccountView() {
  return <section />;
}

export const Account = withSession(AccountView);
