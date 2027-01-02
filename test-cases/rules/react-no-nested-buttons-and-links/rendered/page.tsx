const Mark = () => <svg><path d="M0 0" /></svg>;
const Frame = ({ children }) => <time>{children}</time>;
const More = () => <a href="/more">More</a>;
export const page = (
  <button>
    <p><Mark />Today</p>
    <Frame><More /></Frame>
  </button>
);
