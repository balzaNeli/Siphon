/**
 * Copies text to the clipboard, preferring the async Clipboard API and
 * falling back to a temporary textarea on webviews that lack it.
 */
export async function copyText(text: string): Promise<void> {
  if (navigator.clipboard?.writeText) {
    await navigator.clipboard.writeText(text);
    return;
  }

  const area = document.createElement("textarea");
  area.value = text;
  area.setAttribute("readonly", "");
  area.style.position = "fixed";
  area.style.opacity = "0";
  document.body.appendChild(area);
  area.select();
  const copied = document.execCommand?.("copy") ?? false;
  document.body.removeChild(area);

  if (!copied) {
    throw new Error("Clipboard unavailable");
  }
}
