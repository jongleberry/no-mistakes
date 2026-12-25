export default function UserPage() {
  return <a onClick={() => fetch("/api/users")}>User</a>;
}
