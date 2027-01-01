async function caption() {
  "use cache";
  return "Forecast";
}
export default async function Weather() {
  return <p>{await caption()}</p>;
}
