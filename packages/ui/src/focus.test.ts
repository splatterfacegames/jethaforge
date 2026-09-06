import { afterEach, describe, expect, it } from "vitest";
import { getTabbableElements } from "./focus";

describe("getTabbableElements", () => {
  afterEach(() => {
    document.body.replaceChildren();
  });

  it("discovers reachable controls in document order and skips excluded controls", () => {
    const container = document.createElement("div");
    container.innerHTML = `
      <a data-testid="link" href="https://example.com">Link</a>
      <button data-testid="button" type="button">Button</button>
      <input data-testid="input" />
      <select data-testid="select"><option>Option</option></select>
      <textarea data-testid="textarea"></textarea>
      <div data-testid="tabindex" tabindex="0">Tabindex</div>
      <div data-testid="editable" contenteditable="true">Editable</div>
      <input data-testid="hidden-input" type="hidden" />
      <button data-testid="disabled" type="button" disabled>Disabled</button>
      <button data-testid="negative" type="button" tabindex="-1">Negative</button>
      <button data-testid="self-hidden" type="button" hidden>Self hidden</button>
      <div hidden><button data-testid="ancestor-hidden" type="button">Ancestor hidden</button></div>
      <div inert><button data-testid="ancestor-inert" type="button">Ancestor inert</button></div>
      <div aria-hidden="true"><button data-testid="ancestor-aria-hidden" type="button">Ancestor aria hidden</button></div>
      <div style="display: none"><button data-testid="ancestor-display-none" type="button">Ancestor display none</button></div>
      <div style="visibility: hidden"><button data-testid="ancestor-visibility-hidden" type="button">Ancestor visibility hidden</button></div>
      <div style="visibility: collapse"><button data-testid="ancestor-visibility-collapse" type="button">Ancestor visibility collapse</button></div>
    `;
    document.body.append(container);

    try {
      expect(getTabbableElements(container).map((element) => element.dataset.testid)).toEqual([
        "link",
        "button",
        "input",
        "select",
        "textarea",
        "tabindex",
        "editable",
      ]);
    } finally {
      container.remove();
    }
  });
});
