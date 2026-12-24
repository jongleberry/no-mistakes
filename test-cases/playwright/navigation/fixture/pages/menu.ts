import type { Page } from '@playwright/test';
import { ROUTES } from '../constants/routes';

const LINKS = { pricing: ROUTES.pricing, team: ROUTES.team };

export class Menu {
  static readonly paths: string[] = [];
  static {
    Menu.paths.push('/unused');
  }

  accessor current = ROUTES.pricing;
  private last?: string;

  constructor(private readonly page: Page) {}

  get home() {
    return '/menu';
  }

  set previous(path: string) {
    this.last = path;
  }

  async openCurrent() {
    await this.page?.goto(this.current);
  }

  async openHome() {
    await this.page.goto(this.home);
  }

  async openAll() {
    const paths = [this.home, ...Object.values(LINKS)];
    await Promise.all(paths.map((path) => this.page.goto(path)));
  }
}
