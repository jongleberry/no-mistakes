import type { Page } from '@playwright/test';

class Navigator {
  constructor(
    private readonly page: Page,
    private readonly path: string,
  ) {}

  async go() {
    await this.page.goto(this.path);
  }
}

class PathPage {
  readonly page: Page;
  readonly path: string;
  readonly navigator: Navigator;

  constructor(page: Page, path: string) {
    this.page = page;
    this.path = path;
    this.navigator = new Navigator(page, `${path}/start`);
  }

  async open() {
    await this.page.goto(this.path);
  }

  openLater = () => this.page.goto(this.path);
}

export class MembersPage extends PathPage {
  constructor(page: Page) {
    super(page, '/members');
  }
}

export class InvitesPage extends PathPage {
  constructor(page: Page) {
    super(page, '/invites');
  }
}

export class DocumentPage extends PathPage {}

export class Workspace {
  readonly members: MembersPage;
  readonly invites: InvitesPage;
  readonly terms: DocumentPage;
  readonly privacy: DocumentPage;

  constructor(page: Page) {
    this.members = new MembersPage(page);
    this.invites = new InvitesPage(page);
    this.terms = new DocumentPage(page, '/terms');
    this.privacy = new DocumentPage(page, '/privacy');
  }
}
