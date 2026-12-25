// Each helper is called here and in forms.tsx with the same literals.
export const sealId = (on: boolean) => (on ? "seal-on" : "seal-off");
export const aliasSeal = sealId;
export default sealId;
const stampId = (on: boolean) => (on ? "stamp-on" : "stamp-off");
export const sealedStamp = () => stampId(true);

export function Badges() {
  return (
    <form>
      <button data-testid={sealId(true)} />
      <button data-testid={sealedStamp()} />
    </form>
  );
}
