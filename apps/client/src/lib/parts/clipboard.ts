/** Copies text. A window without permission for the clipboard selects the text of the element and asks the page to copy it. When that fails too, the text stays selected, so the person can copy it with the keyboard. It returns whether the text is in the clipboard. */
export async function copyText(text: string, shown: HTMLElement): Promise<boolean> {
  try {
    await navigator.clipboard.writeText(text);
    return true;
  } catch {
    getSelection()?.selectAllChildren(shown);
    shown.focus({ preventScroll: true });
    // The old command is the only other way to the clipboard, and WebKit on Linux can refuse the new one.
    // eslint-disable-next-line @typescript-eslint/no-deprecated
    return document.execCommand("copy");
  }
}
