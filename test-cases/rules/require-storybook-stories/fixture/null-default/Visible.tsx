export default function Visible({ active }: { active: boolean }) {
  return active ? <aside /> : null;
}
