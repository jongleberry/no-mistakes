import { Form } from "../../src/bound/Form";
import { save } from "../../src/bound/actions";

export default function Page() {
  save();
  return <Form />;
}
