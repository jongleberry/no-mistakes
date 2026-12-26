export class SettingsPage {
  constructor(private readonly page: any) {}

  async open() {
    await this.page.goto('/settings');
  }
}
