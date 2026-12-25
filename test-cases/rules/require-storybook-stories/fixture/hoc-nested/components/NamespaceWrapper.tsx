import * as hocs from "../lib/with-session";

function AccountView() {
  return <section />;
}

export const Account = hocs.withSession(AccountView);
export const CoveredAccount = hocs.withSession(AccountView);
export const DescribedViaNs = hocs.describeView(AccountView);
