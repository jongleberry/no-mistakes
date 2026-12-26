class SettingsPage {
  constructor(readonly page: any) {}
  async open() {
    await this.page.goto('/settings');
  }
}
export = SettingsPage;
