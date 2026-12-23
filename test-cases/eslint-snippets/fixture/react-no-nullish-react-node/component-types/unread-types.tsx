import type { FC, PropsWithChildren, ReactNode } from "react";
import type * as React from "./other-library";
import type { CardProps } from "./card";

interface PanelProps {
  icon?: ReactNode;
}
interface CardPanelProps extends CardProps {
  icon?: ReactNode;
}

// CardProps is in another file and may declare its own `children?: string` or `icon?: string`.
export const Wrapped = ({ children }: PropsWithChildren<CardProps>) => children ?? "x";
export const Frozen = ({ children }: Readonly<PropsWithChildren<CardProps>>) => children ?? "x";
export const Extended = ({ children }: PropsWithChildren<CardPanelProps>) => children ?? "x";
export const Joined = ({ children }: CardProps & PropsWithChildren) => children ?? "x";
export const Inside: FC<CardProps & PanelProps> = ({ icon }) => icon ?? "x";

// This React is not the react package.
export const Other = ({ children }: React.PropsWithChildren) => children ?? "x";
export const OtherComponent: React.FC<PanelProps> = ({ icon }) => icon ?? "x";

// The types this file can read are still proven.
export const Read = ({ children }: PropsWithChildren<PanelProps>) => children ?? "x"; // report
export const Own: FC<CardPanelProps> = ({ icon }) => icon ?? "x"; // report
export const OwnWrapped = ({ icon }: PropsWithChildren<CardPanelProps>) => icon ?? "x"; // report
export const Direct = ({ icon }: CardProps & PanelProps) => icon ?? "x"; // report
