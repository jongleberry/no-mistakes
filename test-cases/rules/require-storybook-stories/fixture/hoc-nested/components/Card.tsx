import type { ComponentType } from "react";
import { connect, makeTable } from "view-store";
import { describeView, withSession } from "../lib/with-session";

function CardView() {
  return <article />;
}

function withBox<P extends object>(View: ComponentType<P>) {
  return function WithBox(props: P) {
    return <View {...props} />;
  };
}

export const Card = withSession(CardView);
export const LocalBox = withBox(CardView);
export const ConnectedCard = connect(CardView);
export const Columns = makeTable({ columns: 2 });
export const Described = describeView(CardView);
