import { Account } from "../components/Account";
import { Menu } from "../components/Menu";
import Profile from "../components/Profile";
import { Toolbar } from "../components/Toolbar";

export default { title: "All" };
export const everything = {
  render: () => (
    <>
      <Account />
      <Menu />
      <Profile />
      <Toolbar />
    </>
  ),
};
