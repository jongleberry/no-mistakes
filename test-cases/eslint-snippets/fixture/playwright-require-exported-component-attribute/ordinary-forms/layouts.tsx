import { memo } from "react";
import { theme, withOptions } from "./theme";

function Layout({ children }: { children: React.ReactNode }) {
  return <main data-pw="layout">{children}</main>;
}
function Plain({ children }: { children: React.ReactNode }) {
  return <main>{children}</main>; // report
}
function settings() {
  return { theme: "dark" };
}

const Orders = withOptions(Layout, () => <ul>orders</ul>); // report
const Users = withOptions(Layout, () => <ul data-pw="users">users</ul>);
const Pages = withOptions(Plain, () => <ul data-pw="pages">pages</ul>);
const Themed = withOptions(settings, () => <a href="/">home</a>); // report
const ThemedTagged = withOptions(settings, () => <a data-pw="home" href="/" />);
const Imported = withOptions(theme, () => <a href="/">home</a>); // report
const Compared = memo(Layout, (previous, next) => previous === next);
const Totals = withOptions(Layout, () => <p>totals</p>); // report
const Twice = memo(Totals);

export { Compared, Imported, Pages, Themed, ThemedTagged, Twice, Users };
export default Orders;
