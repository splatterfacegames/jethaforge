const TABBABLE_SELECTOR =
  'a[href], button, input, select, textarea, [tabindex], [contenteditable="true"]';

export function getTabbableElements(container: HTMLElement): HTMLElement[] {
  return Array.from(container.querySelectorAll<HTMLElement>(TABBABLE_SELECTOR)).filter((element) => {
    const naturalEditable = element.getAttribute("contenteditable") === "true" && !element.hasAttribute("tabindex");
    if ((!naturalEditable && element.tabIndex < 0) || element.matches(":disabled")) return false;
    if (element instanceof HTMLInputElement && element.type === "hidden") return false;
    if (element.closest('[hidden], [inert], [aria-hidden="true"]')) return false;
    for (let ancestor: HTMLElement | null = element; ancestor; ancestor = ancestor.parentElement) {
      const style = getComputedStyle(ancestor);
      if (
        style.display === "none" ||
        style.visibility === "hidden" ||
        style.visibility === "collapse"
      ) return false;
      if (ancestor === container) break;
    }
    return true;
  });
}
