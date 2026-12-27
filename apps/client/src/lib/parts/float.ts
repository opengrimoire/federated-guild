import { autoUpdate, computePosition, flip, offset, type Placement, shift, size } from "@floating-ui/dom";

/** Space between a surface and its anchor, and between a surface and the edge of the window, in pixels. */
const GAP = 4;
const EDGE = 8;

/** Shows an element above the page, beside its anchor and inside the window. Returns how to stop. */
export function float(element: HTMLElement, anchor: Element, placement: Placement): () => void {
  element.popover = "manual";
  element.showPopover();
  const place = async (): Promise<void> => {
    const { x, y } = await computePosition(anchor, element, {
      placement,
      strategy: "fixed",
      middleware: [
        offset(GAP),
        // A surface beside its anchor goes below or above it if both sides are too narrow.
        flip({ padding: EDGE, fallbackAxisSideDirection: placement.startsWith("right") ? "end" : "none" }),
        shift({ padding: EDGE }),
        size({
          padding: EDGE,
          apply: ({ availableHeight, rects }) => {
            element.style.maxHeight = `${String(Math.max(0, availableHeight))}px`;
            element.style.setProperty("--anchor-width", `${String(rects.reference.width)}px`);
          },
        }),
      ],
    });
    element.style.inset = `${String(Math.round(y))}px auto auto ${String(Math.round(x))}px`;
  };
  return autoUpdate(anchor, element, () => {
    place().catch(reportError);
  });
}
