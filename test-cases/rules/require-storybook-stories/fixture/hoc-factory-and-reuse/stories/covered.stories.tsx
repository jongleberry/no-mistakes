import { Card } from "../components/Card";
import { CoveredFactoryBanner, CoveredReusedPanel } from "../components/Panels";

export default { title: "Covered" };
export const everything = {
  render: () => (
    <>
      <Card />
      <CoveredReusedPanel />
      <CoveredFactoryBanner />
    </>
  ),
};
