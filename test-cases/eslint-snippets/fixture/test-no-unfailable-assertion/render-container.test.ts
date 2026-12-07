import { expect } from "vitest";
import * as rtl from "@testing-library/react";
import { render } from "@testing-library/react";
import { renderWithProviders } from "./test-utils";

declare const ui: unknown;
declare const detached: HTMLElement;
declare const renderOpts: { container?: HTMLElement };
declare const renderArgs: [unknown, { container?: HTMLElement }];

// Positive cases (render-container-in-document)
const { container } = render(ui);
expect(container).toBeInTheDocument();

const { container: root } = render(ui);
expect(root).toBeInTheDocument();

const view = render(ui);
expect(view.container).toBeInTheDocument();
expect(render(ui).container).toBeInTheDocument();

const rootAlias = view.container;
expect(rootAlias).toBeInTheDocument();

const { container: rtlContainer } = rtl.render(ui);
expect(rtlContainer).toBeInTheDocument();

const { container: optContainer } = render(ui, { hydrate: false });
expect(optContainer).toBeDefined();

const { container: truthyContainer } = render(ui);
expect(truthyContainer).toBeTruthy();

const { container: notNullContainer } = render(ui);
expect(notNullContainer).not.toBeNull();

// no-mistakes-disable-next-line test-no-unfailable-assertion -- verifies custom mount container
expect(container).toBeInTheDocument();

// Near-misses (allowed)
expect(container.firstChild).toBeInTheDocument();
expect(container.querySelector("svg")).toBeInTheDocument();
expect(container).not.toBeEmptyDOMElement();
expect(container).toHaveTextContent("Loading");
expect(container).not.toBeInTheDocument();

const { container: helperContainer } = renderWithProviders(ui);
expect(helperContainer).toBeInTheDocument();

const { container: customContainer } = render(ui, { container: detached });
expect(customContainer).toBeInTheDocument();

const { container: detachedBaseContainer } = render(ui, { baseElement: detached });
expect(detachedBaseContainer).toBeInTheDocument();

const { container: spreadArgsContainer } = render(...renderArgs);
expect(spreadArgsContainer).toBeInTheDocument();

const { container: opaqueOptsContainer } = render(ui, renderOpts);
expect(opaqueOptsContainer).toBeInTheDocument();

const localRender = () => ({ container: detached });
const { container: localContainer } = localRender();
expect(localContainer).toBeInTheDocument();
