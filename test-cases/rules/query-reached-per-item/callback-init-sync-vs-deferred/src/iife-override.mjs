function installOverride() {
  Promise.resolve = () => null;
}
installOverride();
