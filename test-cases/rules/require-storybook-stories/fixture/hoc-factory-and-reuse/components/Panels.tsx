import { connect, observer } from "view-store";
import { describeCard, makeBanner } from "../lib/helpers";
import { Card } from "./Card";

const LocalPanel = connect(Card);

export const ReusedPanel = observer(describeCard(LocalPanel), LocalPanel);
export const CoveredReusedPanel = observer(describeCard(LocalPanel), LocalPanel);
export const FactoryBanner = observer(makeBanner());
export const CoveredFactoryBanner = observer(makeBanner());
