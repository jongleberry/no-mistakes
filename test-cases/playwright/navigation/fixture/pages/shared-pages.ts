import type { Page } from '@playwright/test';

/** Each folder creates its subfolder, which is a folder too. */
export class FolderPage {
  constructor(
    private readonly page: Page,
    private readonly path: string,
  ) {}

  async open() {
    await this.page.goto(this.path);
  }

  child() {
    return new FolderPage(this.page, '/folder/child');
  }
}

let current: string;

export class CurrentPage {
  constructor(page: Page, path: string) {
    current = path;
  }
}

export const openCurrent = (page: Page) => page.goto(current);

type Constructor = new (...values: any[]) => { page: Page };

const withPath = (Base: Constructor, path: string) =>
  class extends Base {
    async open() {
      await this.page.goto(path);
    }
  };

class PlainPage {
  constructor(readonly page: Page) {}
}

export const GuidePage = withPath(PlainPage, '/guide');
export const TourPage = withPath(PlainPage, '/tour');

export const pageAt = (page: Page, path: string) => ({
  open: () => page.goto(path),
});

class Cell {
  constructor(
    private readonly page: Page,
    private readonly path: string,
  ) {}

  open() {
    return this.page.goto(this.path);
  }
}

class Row {
  readonly cells: Cell[];

  constructor(page: Page) {
    this.cells = [
      new Cell(page, '/cell/1'),
      new Cell(page, '/cell/2'),
      new Cell(page, '/cell/3'),
      new Cell(page, '/cell/4'),
      new Cell(page, '/cell/5'),
      new Cell(page, '/cell/6'),
    ];
  }
}

class Table {
  readonly rows: Row[];

  constructor(page: Page) {
    this.rows = [
      new Row(page),
      new Row(page),
      new Row(page),
      new Row(page),
      new Row(page),
      new Row(page),
      new Row(page),
    ];
  }
}

/** More page objects than the evaluation tells apart. */
export class Sheets {
  readonly tables: Table[];
  readonly last: Cell;

  constructor(page: Page) {
    this.tables = [
      new Table(page),
      new Table(page),
      new Table(page),
      new Table(page),
      new Table(page),
      new Table(page),
    ];
    this.last = new Cell(page, '/last');
  }
}
