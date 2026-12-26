import { createContext } from "react";
import { connect, makeTable, observer } from "view-store";
import * as hocs from "../lib/with-session";
import { describeView, withSession } from "../lib/with-session";
import * as cards from "./Card";
import { Card, Columns, ConnectedCard, Described, LocalBox } from "./Card";

function CardView() {
  return <article />;
}

const mapState = (state: unknown) => state;

export const Menu = observer(Card);
export const BoxedMenu = observer(LocalBox);
export const ConnectedMenu = observer(ConnectedCard);
export const NamespaceArgMenu = observer(cards.Card);
export const CoveredMenu = observer(Card);

const LocalCard = connect(CardView);
const CurriedCard = connect(mapState)(CardView);
const SessionCard = withSession(CardView);
const NamespaceSessionCard = hocs.withSession(CardView);
const LocalDescribed = describeView(CardView);
const NamespaceDescribed = hocs.describeView(CardView);

export const LocalMenu = observer(LocalCard);
export const CurriedMenu = observer(CurriedCard);
export const SessionMenu = observer(SessionCard);
export const NamespaceSessionMenu = observer(NamespaceSessionCard);
export const LocalDescribedMenu = observer(LocalDescribed);
export const NamespaceDescribedMenu = observer(NamespaceDescribed);
export const CoveredLocalMenu = observer(LocalCard);

export const DirectTable = makeTable({ columns: 2 });
const TableConfig = makeTable({ columns: 2 });
export const LocalTableMenu = observer(TableConfig);
export const ImportedTableMenu = observer(Columns);
export const ImportedDescribedMenu = observer(Described);
const Ctx = createContext(CardView);
export const ContextMenu = observer(Ctx);

const LoopA = connect(LoopB);
const LoopB = connect(LoopA);
export const LocalCycle = observer(LoopA);
