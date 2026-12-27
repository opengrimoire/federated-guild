import type { Placement } from "@floating-ui/dom";
import type { Attachment } from "svelte/attachments";
import { float } from "./float";
import { openLayer } from "./layers";

/** Time that the pointer rests on an element before its note appears, in milliseconds. */
export const HOVER_DELAY = 400;

let lastId = 0;

/** Shows a short note beside an element, for the pointer and for the keyboard. */
export function tooltip(text: string, placement: Placement = "bottom"): Attachment<HTMLElement> {
  return (anchor) => {
    let timer: ReturnType<typeof setTimeout> | undefined;
    let close: (() => void) | undefined;

    const show = (): void => {
      clearTimeout(timer);
      if (close) return;
      const note = document.createElement("div");
      note.id = `tooltip-${String(++lastId)}`;
      note.role = "tooltip";
      note.className = "floating pointer-events-none max-w-prose px-2 py-1 text-note text-text";
      note.textContent = text;
      anchor.after(note);
      // An icon button already has this text as its name, so it is not read twice.
      const describes = anchor.getAttribute("aria-label") !== text;
      if (describes) anchor.setAttribute("aria-describedby", note.id);
      const stop = float(note, anchor, placement);
      const leave = openLayer({ elements: [anchor], closesOutside: true, close: () => close?.() });
      close = () => {
        close = undefined;
        leave();
        stop();
        note.remove();
        if (describes) anchor.removeAttribute("aria-describedby");
      };
    };
    const hide = (): void => {
      clearTimeout(timer);
      close?.();
    };

    const listeners = new AbortController();
    const { signal } = listeners;
    anchor.addEventListener(
      "pointerenter",
      ({ pointerType }) => {
        if (pointerType !== "touch") timer = setTimeout(show, HOVER_DELAY);
      },
      { signal },
    );
    anchor.addEventListener("pointerleave", hide, { signal });
    anchor.addEventListener("pointerdown", hide, { signal });
    // Something that cannot be used yet answers a press with its note.
    anchor.addEventListener(
      "click",
      () => {
        if (anchor.ariaDisabled === "true") show();
      },
      { signal },
    );
    anchor.addEventListener(
      "focus",
      () => {
        if (anchor.matches(":focus-visible")) show();
      },
      { signal },
    );
    anchor.addEventListener("blur", hide, { signal });
    return () => {
      listeners.abort();
      hide();
    };
  };
}
