const pick = (mode, options = { next: { basePath: "/docs" } }) => options.next;
export default pick(...["live", { next: {} }]);
