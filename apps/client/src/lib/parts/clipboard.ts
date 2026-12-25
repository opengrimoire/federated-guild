/** Copies text. A window without permission for the clipboard selects the text of the element instead, so the person can copy it with the keyboard. It returns whether the text is in the clipboard. */
export async function copyText(text: string, shown: HTMLElement): Promise<boolean> {
  try {
    await navigator.clipboard.writeText(text);
    return true;
  } catch {
    getSelection()?.selectAllChildren(shown);
    shown.focus({ preventScroll: true });
    return false;
  }
}
