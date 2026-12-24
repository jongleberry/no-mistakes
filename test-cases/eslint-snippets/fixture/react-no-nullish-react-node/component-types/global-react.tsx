interface PanelProps {
  icon?: React.ReactNode;
}

export const Panel: React.FC<PanelProps> = ({ icon }) => <p>{icon ?? "x"}</p>; // report
export const Body = ({ children }: React.PropsWithChildren) => <p>{children ?? "x"}</p>; // report
