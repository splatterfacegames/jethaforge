import { StrictMode, createRef } from "react";
import { act, fireEvent, render, screen } from "@testing-library/react";
import userEvent from "@testing-library/user-event";
import { describe, expect, it, vi } from "vitest";
import { Button, ButtonGroup, Checkbox, Input, Select, Switch, Textarea } from "./Controls";
import { semanticTokens } from "./tokens";
import { readFileSync } from "node:fs";

const animalOptions = [
  { value: "cat", label: "Cat" },
  { value: "dog", label: "Dog" },
  { value: "bird", label: "Bird" },
];

const shellCss = readFileSync("packages/ui/src/styles.css", "utf8");
const controlsCss = readFileSync("packages/ui/src/controls.css", "utf8");

describe("shared controls", () => {
  it("keeps an icon supplied as icon-only children visible and activatable", async () => {
    const click = vi.fn();
    render(<><style>{controlsCss}</style><Button iconOnly aria-label="Refresh" onClick={click}><svg data-testid="refresh-icon" aria-hidden="true" /></Button></>);
    const icon = screen.getByTestId("refresh-icon");
    expect(getComputedStyle(icon.parentElement!).position).not.toBe("absolute");
    expect(getComputedStyle(icon.parentElement!).clip).not.toBe("rect(0px, 0px, 0px, 0px)");
    await userEvent.click(screen.getByRole("button", { name: "Refresh" }));
    expect(click).toHaveBeenCalledOnce();
  });

  it.each(["leftIcon", "rightIcon"] as const)("keeps explicit %s visible with children as its screen-reader label", iconProp => {
    render(<><style>{controlsCss}</style><Button iconOnly {...{ [iconProp]: <svg data-testid="explicit-icon" aria-hidden="true" /> }}>Refresh</Button></>);
    expect(screen.getByRole("button", { name: "Refresh" })).toBeInTheDocument();
    expect(getComputedStyle(screen.getByTestId("explicit-icon").parentElement!).position).not.toBe("absolute");
    expect(getComputedStyle(screen.getByText("Refresh")).position).toBe("absolute");
  });

  it("lays out icon and text children inline even when global SVG styles use display block", () => {
    render(<><style>{controlsCss}{"svg { display: block; }"}</style><Button style={{ gap: "12px" }}><svg data-testid="label-icon" aria-hidden="true" />Refresh</Button></>);
    const label = screen.getByText("Refresh");
    expect(label).toContainElement(screen.getByTestId("label-icon"));
    expect(getComputedStyle(label).display).toBe("inline-flex");
    expect(getComputedStyle(label).alignItems).toBe("center");
    expect(getComputedStyle(label).gap).toBe("12px");
  });

  it("retains semantic button colors and control typography inside the shell", () => {
    // jsdom does not resolve custom properties: substitute the actual shared
    // light-theme token values while keeping the production selectors intact.
    const tokens = { ...semanticTokens.shared, ...semanticTokens.light };
    const resolveTokens = (css: string) => css.replace(/var\(--atelier-([\w-]+)\)/g, (match, name: string) => tokens[name as keyof typeof tokens] ?? match);
    render(<><style>{resolveTokens(`${shellCss}\n${controlsCss}`)}</style><div className="atelier-shell">
      <Button>Save</Button><Button variant="danger">Delete</Button><Button variant="success">Done</Button>
      <Button variant="secondary">Cancel</Button><Input label="Name" /><Select label="Kind" options={[]} />
    </div></>);
    const colorProbe = document.createElement("span");
    colorProbe.style.color = semanticTokens.light["color-on-accent"];
    document.body.appendChild(colorProbe);
    const onAccent = getComputedStyle(colorProbe).color;
    colorProbe.remove();
    for (const name of ["Save", "Delete", "Done"]) {
      expect(getComputedStyle(screen.getByRole("button", { name })).color).toBe(onAccent);
    }
    expect(getComputedStyle(screen.getByRole("button", { name: "Save" })).fontSize).toBe("14px");
    expect(getComputedStyle(screen.getByLabelText("Name")).fontSize).toBe("14px");
    expect(getComputedStyle(screen.getByLabelText("Kind")).fontSize).toBe("14px");
  });
  it("keeps a loading button named and prevents activation", async () => {
    const click = vi.fn();
    const ref = createRef<HTMLButtonElement>();
    render(<Button ref={ref} loading onClick={click}>Save</Button>);
    const button = screen.getByRole("button", { name: "Save" });
    expect(ref.current).toBe(button);
    expect(button).toHaveAttribute("aria-busy", "true");
    await userEvent.click(button);
    expect(click).not.toHaveBeenCalled();
    expect(button).toBeDisabled();
  });

  it("supports an icon-only accessible name and grouped buttons", () => {
    render(<ButtonGroup aria-label="Edit"><Button iconOnly aria-label="Add" leftIcon={<span>+</span>} /></ButtonGroup>);
    expect(screen.getByRole("group", { name: "Edit" })).toContainElement(screen.getByRole("button", { name: "Add" }));
  });

  it("associates labels and error text while preserving caller descriptions and refs", async () => {
    const ref = createRef<HTMLInputElement>();
    render(<><p id="hint">Required for login</p><Input ref={ref} label="Email" helperText="Unused" errorMessage="Enter an email" aria-describedby="hint" containerClassName="field" /></>);
    const input = screen.getByLabelText("Email");
    await userEvent.type(input, "a@example.com");
    expect(ref.current).toBe(input);
    expect(input).toHaveValue("a@example.com");
    expect(input).toHaveAccessibleDescription("Required for login Enter an email");
    expect(input).toHaveAttribute("aria-invalid", "true");
    expect(screen.queryByText("Unused")).not.toBeInTheDocument();
    expect(input).not.toHaveAttribute("containerClassName");
  });

  it("supports textarea typing and disabled inputs", async () => {
    render(<><Textarea label="Notes" helperText="Optional" /><Input label="Locked" disabled /></>);
    await userEvent.type(screen.getByLabelText("Notes"), "First{Enter}Second");
    expect(screen.getByLabelText("Notes")).toHaveValue("First\nSecond");
    expect(screen.getByLabelText("Notes")).toHaveAccessibleDescription("Optional");
    expect(screen.getByLabelText("Locked")).toBeDisabled();
  });

  it("uses a native select with disabled options, a forwarded ref, and value callbacks", async () => {
    const change = vi.fn();
    const ref = createRef<HTMLSelectElement>();
    render(<Select label="Animal" ref={ref} onChange={change} options={[{ value: "cat", label: "Cat" }, { value: "dog", label: "Dog", disabled: true }, { value: "bird", label: "Bird" }]} />);
    const select = screen.getByRole("combobox", { name: "Animal" });
    expect(select.tagName).toBe("SELECT");
    expect(ref.current).toBe(select);
    await userEvent.tab();
    expect(select).toHaveFocus();
    await userEvent.selectOptions(select, "dog");
    expect(change).not.toHaveBeenCalled();
    await userEvent.selectOptions(select, "bird");
    expect(change).toHaveBeenLastCalledWith("bird");
  });

  it("starts an omitted single select on its disabled placeholder", () => {
    const change = vi.fn();
    const formRef = createRef<HTMLFormElement>();
    render(<form ref={formRef}>
      <Select label="Animal" name="animal" onChange={change} options={animalOptions} />
    </form>);
    const select = screen.getByRole("combobox", { name: "Animal" }) as HTMLSelectElement;
    const placeholder = select.options[0];
    expect(select.value).toBe("");
    expect(placeholder.selected).toBe(true);
    expect(placeholder.defaultSelected).toBe(true);
    expect(Array.from(select.options).slice(1).every((option) => !option.selected)).toBe(true);
    expect(new FormData(formRef.current!).get("animal")).toBe("");
    expect(change).not.toHaveBeenCalled();
  });

  it("keeps an omitted single select empty while searching and after reset", async () => {
    const user = userEvent.setup();
    const change = vi.fn();
    const formRef = createRef<HTMLFormElement>();
    render(<form ref={formRef}>
      <Select label="Animal" name="animal" searchable onChange={change} options={animalOptions} />
    </form>);
    const select = screen.getByRole("combobox", { name: "Animal" }) as HTMLSelectElement;
    const placeholder = select.options[0];
    const search = screen.getByRole("searchbox", { name: "Search Animal" });
    expect(select.value).toBe("");
    await user.type(search, "dog");
    expect(select.value).toBe("");
    await user.selectOptions(select, "dog");
    expect(select.value).toBe("dog");
    change.mockClear();

    act(() => formRef.current!.reset());
    expect(select.value).toBe("");
    expect(placeholder.selected).toBe(true);
    expect(placeholder.defaultSelected).toBe(true);
    expect(Array.from(select.options).slice(1).every((option) => !option.selected)).toBe(true);
    expect(new FormData(formRef.current!).get("animal")).toBe("");
    expect(change).not.toHaveBeenCalled();
    await act(async () => {});
    expect(search).toHaveValue("");
  });

  it("starts and resets an omitted multiple select with no selected options", async () => {
    const user = userEvent.setup();
    const change = vi.fn();
    const formRef = createRef<HTMLFormElement>();
    render(<form ref={formRef}>
      <Select label="Tags" name="tags" multiple onChange={change} options={animalOptions} />
    </form>);
    const select = screen.getByRole("listbox", { name: "Tags" }) as HTMLSelectElement;
    expect(Array.from(select.selectedOptions)).toHaveLength(0);
    expect(new FormData(formRef.current!).getAll("tags")).toEqual([]);
    await user.selectOptions(select, "dog");
    expect(Array.from(select.selectedOptions, (option) => option.value)).toEqual(["dog"]);
    change.mockClear();

    act(() => formRef.current!.reset());
    expect(Array.from(select.options).filter((option) => option.selected)).toHaveLength(0);
    expect(Array.from(select.options).every((option) => !option.selected)).toBe(true);
    expect(new FormData(formRef.current!).getAll("tags")).toEqual([]);
    expect(change).not.toHaveBeenCalled();
  });

  it("restores a non-first single default through form.reset and a reset button", async () => {
    const user = userEvent.setup();
    const change = vi.fn();
    const formRef = createRef<HTMLFormElement>();
    render(<form ref={formRef}>
      <Select label="Animal" name="animal" defaultValue="dog" onChange={change} options={animalOptions} />
      <button type="reset">Reset native select</button>
    </form>);
    const select = screen.getByRole("combobox", { name: "Animal" });
    const form = formRef.current!;
    expect(select).toHaveValue("dog");
    await user.selectOptions(select, "cat");
    change.mockClear();

    act(() => form.reset());
    expect(select).toHaveValue("dog");
    expect(new FormData(form).get("animal")).toBe("dog");
    expect(change).not.toHaveBeenCalled();

    await user.selectOptions(select, "cat");
    change.mockClear();
    fireEvent.click(screen.getByRole("button", { name: "Reset native select" }));
    expect(select).toHaveValue("dog");
    expect(new FormData(form).get("animal")).toBe("dog");
    expect(change).not.toHaveBeenCalled();
  });

  it("restores multiple defaults through search and rerender", async () => {
    const user = userEvent.setup();
    const change = vi.fn();
    const formRef = createRef<HTMLFormElement>();
    const view = render(<form ref={formRef}>
      <Select label="Tags" name="tags" searchable multiple defaultValue={["dog", "bird"]} onChange={change} options={animalOptions} />
    </form>);
    const select = screen.getByRole("listbox", { name: "Tags" }) as HTMLSelectElement;
    const form = formRef.current!;
    await user.deselectOptions(select, ["dog", "bird"]);
    await user.selectOptions(select, "cat");
    expect(Array.from(select.selectedOptions, (option) => option.value)).toEqual(["cat"]);
    const search = screen.getByRole("searchbox", { name: "Search Tags" });
    await user.type(search, "cat");
    const callsBeforeReset = change.mock.calls.length;

    act(() => form.reset());
    expect(Array.from(select.selectedOptions, (option) => option.value)).toEqual(["dog", "bird"]);
    expect(new FormData(form).getAll("tags")).toEqual(["dog", "bird"]);
    expect(change).toHaveBeenCalledTimes(callsBeforeReset);

    await act(async () => {});
    expect(search).toHaveValue("");
    view.rerender(<form ref={formRef}>
      <Select label="Tags" name="tags" searchable multiple defaultValue={["dog", "bird"]} onChange={change} options={animalOptions} />
    </form>);
    const searchAfterRerender = screen.getByRole("searchbox", { name: "Search Tags" });
    await user.type(searchAfterRerender, "cat");
    expect(screen.getByRole("option", { name: "Dog" })).toBeInTheDocument();
    expect(screen.getByRole("option", { name: "Bird" })).toBeInTheDocument();
    expect(Array.from(select.selectedOptions, (option) => option.value)).toEqual(["dog", "bird"]);
    expect(new FormData(form).getAll("tags")).toEqual(["dog", "bird"]);
  });

  it("leaves selection and search unchanged when form reset is prevented", async () => {
    const user = userEvent.setup();
    const change = vi.fn();
    render(<form onReset={(event) => event.preventDefault()}>
      <Select label="Animal" name="animal" searchable defaultValue="dog" onChange={change} options={animalOptions} />
    </form>);
    const select = screen.getByRole("combobox", { name: "Animal" }) as HTMLSelectElement;
    await user.selectOptions(select, "cat");
    const search = screen.getByRole("searchbox", { name: "Search Animal" });
    await user.type(search, "ca");
    change.mockClear();

    act(() => select.form!.reset());
    await act(async () => {});
    expect(select).toHaveValue("cat");
    expect(search).toHaveValue("ca");
    expect(change).not.toHaveBeenCalled();
  });

  it("resets a select owned by an external form", async () => {
    const user = userEvent.setup();
    render(<>
      <form id="external-form" />
      <Select form="external-form" label="Animal" name="animal" defaultValue="dog" options={animalOptions} />
    </>);
    const select = screen.getByRole("combobox", { name: "Animal" }) as HTMLSelectElement;
    const form = document.getElementById("external-form") as HTMLFormElement;
    await user.selectOptions(select, "cat");
    act(() => form.reset());
    await act(async () => {});
    expect(select).toHaveValue("dog");
    expect(new FormData(form).get("animal")).toBe("dog");
  });

  it("reapplies the controlled value after a native form reset", async () => {
    const change = vi.fn();
    const formRef = createRef<HTMLFormElement>();
    render(<form ref={formRef}>
      <Select label="Animal" name="animal" value="bird" defaultValue="dog" onChange={change} options={animalOptions} />
    </form>);
    const select = screen.getByRole("combobox", { name: "Animal" }) as HTMLSelectElement;
    act(() => formRef.current!.reset());
    await act(async () => {});
    expect(select).toHaveValue("bird");
    expect(new FormData(formRef.current!).get("animal")).toBe("bird");
    expect(change).not.toHaveBeenCalled();
  });

  it("cancels queued reset bookkeeping when an uncontrolled select unmounts", async () => {
    const change = vi.fn();
    const callbackRef = vi.fn();
    const view = render(<form data-testid="reset-form">
      <Select ref={callbackRef} label="Animal" name="animal" defaultValue="dog" onChange={change} options={animalOptions} />
    </form>);
    const select = screen.getByRole("combobox", { name: "Animal" }) as HTMLSelectElement;
    const form = select.form!;
    expect(callbackRef).toHaveBeenNthCalledWith(1, select);

    act(() => {
      form.reset();
      view.rerender(<form data-testid="reset-form" />);
    });
    await act(async () => {});
    expect(change).not.toHaveBeenCalled();
    expect(callbackRef).toHaveBeenLastCalledWith(null);
  });

  it("preserves callback-ref cleanup on replacement and detach", () => {
    const firstCleanup = vi.fn();
    const secondCleanup = vi.fn();
    const firstRef = vi.fn((node: HTMLSelectElement | null) => {
      if (node) return () => firstCleanup();
    });
    const secondRef = vi.fn((node: HTMLSelectElement | null) => {
      if (node) return () => secondCleanup();
    });
    const view = render(<Select ref={firstRef} label="Animal" options={animalOptions} />);
    const select = screen.getByRole("combobox", { name: "Animal" });
    expect(firstRef).toHaveBeenCalledWith(select);

    view.rerender(<Select ref={secondRef} label="Animal" options={animalOptions} />);
    expect(firstCleanup).toHaveBeenCalledTimes(1);
    expect(firstRef).toHaveBeenCalledTimes(1);
    expect(secondRef).toHaveBeenCalledTimes(1);
    expect(secondRef).toHaveBeenCalledWith(select);

    view.unmount();
    expect(secondCleanup).toHaveBeenCalledTimes(1);
    expect(secondRef).toHaveBeenCalledTimes(1);
  });

  it.each([
    ["Checkbox", (ref: (node: HTMLInputElement | null) => void | (() => void)) => <Checkbox ref={ref} label="Enabled" />],
    ["Switch", (ref: (node: HTMLInputElement | null) => void | (() => void)) => <Switch ref={ref} label="Notify" />],
  ] as const)("forwards %s callback-ref cleanup through root StrictMode", (name, renderControl) => {
    const firstCleanup = vi.fn();
    const secondCleanup = vi.fn();
    const firstRef = vi.fn((node: HTMLInputElement | null) => node ? () => firstCleanup() : undefined);
    const secondRef = vi.fn((node: HTMLInputElement | null) => node ? () => secondCleanup() : undefined);
    const role = name === "Checkbox" ? "checkbox" : "switch";
    const view = render(<StrictMode>{renderControl(firstRef)}</StrictMode>);
    const input = screen.getByRole(role, { name: name === "Checkbox" ? "Enabled" : "Notify" });

    expect(firstRef).toHaveBeenCalledTimes(2);
    expect(firstRef.mock.calls.every(([node]) => node === input)).toBe(true);
    expect(firstRef.mock.calls.some(([node]) => node === null)).toBe(false);
    expect(firstCleanup).toHaveBeenCalledTimes(1);

    view.rerender(<StrictMode>{renderControl(firstRef)}</StrictMode>);
    expect(firstRef).toHaveBeenCalledTimes(2);
    expect(firstCleanup).toHaveBeenCalledTimes(1);

    firstCleanup.mockClear();
    view.rerender(<StrictMode>{renderControl(secondRef)}</StrictMode>);
    expect(firstCleanup).toHaveBeenCalledTimes(1);
    expect(secondRef).toHaveBeenCalledTimes(1);
    expect(secondRef).toHaveBeenCalledWith(input);
    expect(secondCleanup).not.toHaveBeenCalled();
    expect(secondRef.mock.calls.some(([node]) => node === null)).toBe(false);

    view.rerender(<StrictMode>{renderControl(secondRef)}</StrictMode>);
    expect(secondRef).toHaveBeenCalledTimes(1);
    expect(secondCleanup).not.toHaveBeenCalled();

    view.unmount();
    expect(secondCleanup).toHaveBeenCalledTimes(1);
    expect(secondRef.mock.calls.some(([node]) => node === null)).toBe(false);
  });

  it("preserves legacy callback nulls and object-ref detachment", () => {
    const legacyRef = vi.fn();
    const objectRef = createRef<HTMLInputElement>();
    const view = render(<Checkbox ref={legacyRef} label="Legacy" />);
    const input = screen.getByRole("checkbox", { name: "Legacy" });
    expect(legacyRef).toHaveBeenCalledWith(input);

    view.rerender(<Checkbox ref={objectRef} label="Legacy" />);
    expect(legacyRef).toHaveBeenLastCalledWith(null);
    expect(objectRef.current).toBe(input);

    view.unmount();
    expect(objectRef.current).toBeNull();
  });

  it("updates Checkbox indeterminate state on the live input after ref replay and replacement", () => {
    const firstCleanup = vi.fn();
    const secondCleanup = vi.fn();
    const firstRef = vi.fn((node: HTMLInputElement | null) => node ? () => firstCleanup() : undefined);
    const secondRef = vi.fn((node: HTMLInputElement | null) => node ? () => secondCleanup() : undefined);
    const view = render(<StrictMode><Checkbox ref={firstRef} label="Indeterminate" indeterminate /></StrictMode>);
    const input = screen.getByRole("checkbox", { name: "Indeterminate" }) as HTMLInputElement;
    expect(input.indeterminate).toBe(true);

    view.rerender(<StrictMode><Checkbox ref={secondRef} label="Indeterminate" indeterminate={false} /></StrictMode>);
    expect(firstCleanup).toHaveBeenCalledTimes(2);
    expect(secondRef).toHaveBeenCalledWith(input);
    expect(input.indeterminate).toBe(false);

    view.rerender(<StrictMode><Checkbox ref={secondRef} label="Indeterminate" indeterminate /></StrictMode>);
    expect(secondRef).toHaveBeenCalledTimes(1);
    expect(input.indeterminate).toBe(true);
    view.unmount();
    expect(secondCleanup).toHaveBeenCalledTimes(1);
  });

  it("re-attaches callback refs under root StrictMode without a stale native node", async () => {
    const user = userEvent.setup();
    const cleanupRef = vi.fn();
    const callbackRef = vi.fn((node: HTMLSelectElement | null) => {
      if (node) return cleanupRef;
    });
    const view = render(<StrictMode><form>
      <Select ref={callbackRef} label="Animal" name="animal" defaultValue="dog" searchable options={animalOptions} />
    </form></StrictMode>);
    const select = screen.getByRole("combobox", { name: "Animal" }) as HTMLSelectElement;
    expect(callbackRef).toHaveBeenCalledTimes(2);
    expect(callbackRef.mock.calls.every(([node]) => node === select)).toBe(true);
    expect(cleanupRef).toHaveBeenCalledTimes(1);

    await user.selectOptions(select, "cat");
    const search = screen.getByRole("searchbox", { name: "Search Animal" });
    await user.type(search, "ca");
    act(() => select.form!.reset());
    await act(async () => {});
    expect(select).toHaveValue("dog");
    expect(search).toHaveValue("");

    view.unmount();
    expect(cleanupRef).toHaveBeenCalledTimes(2);
    expect(callbackRef).toHaveBeenCalledTimes(2);
  });

  it("supports search and multiple select values", async () => {
    const change = vi.fn();
    render(<Select label="Tags" searchable multiple onChange={change} options={[{ value: "cat", label: "Cat" }, { value: "dog", label: "Dog" }]} />);
    const search = screen.getByRole("searchbox", { name: "Search Tags" });
    await userEvent.type(search, "cat");
    expect(screen.queryByRole("option", { name: "Dog" })).not.toBeInTheDocument();
    await userEvent.clear(search);
    await userEvent.selectOptions(screen.getByRole("listbox"), ["cat", "dog"]);
    expect(change).toHaveBeenLastCalledWith(["cat", "dog"]);
    await userEvent.type(screen.getByRole("searchbox", { name: "Search Tags" }), "cat");
    expect(screen.getByRole("option", { name: "Cat" })).toBeInTheDocument();
  });

  it("toggles uncontrolled checkbox and switch with labels and keyboard", async () => {
    const ref = createRef<HTMLInputElement>();
    render(<><Checkbox ref={ref} label="Enabled" description="Allow access" indeterminate /><Switch label="Notify" defaultChecked /><Checkbox label="Locked" disabled /></>);
    const checkbox = screen.getByRole("checkbox", { name: "Enabled" });
    expect(ref.current?.indeterminate).toBe(true);
    expect(checkbox).toHaveAccessibleDescription("Allow access");
    await userEvent.click(screen.getByText("Enabled"));
    expect(checkbox).toBeChecked();
    await userEvent.tab();
    const toggle = screen.getByRole("switch", { name: "Notify" });
    expect(toggle).toHaveFocus();
    await userEvent.keyboard(" ");
    expect(toggle).not.toBeChecked();
    await userEvent.click(screen.getByText("Locked"));
    expect(screen.getByRole("checkbox", { name: "Locked" })).not.toBeChecked();
  });
});
