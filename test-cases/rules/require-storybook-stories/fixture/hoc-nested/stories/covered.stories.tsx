import { CoveredLocalMenu, CoveredMenu } from "../components/Menu";
import { CoveredAccount } from "../components/NamespaceWrapper";

export default { title: "Covered" };
export const everything = {
  render: () => (
    <>
      <CoveredMenu />
      <CoveredLocalMenu />
      <CoveredAccount />
    </>
  ),
};
