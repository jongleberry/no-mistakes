import { Loader } from "../../ui/Loader";

const Body = () => <Loader />;

class Header extends React.Component {
  render() {
    return <Body />;
  }
}

export default function Page() {
  return <Header />;
}
