/** Edits through the browser keep the undo history. */
export function replaceSelection(input: HTMLTextAreaElement, text: string) {
  input.focus({ preventScroll: true })
  if (document.execCommand?.('insertText', false, text)) return
  input.setRangeText(text, input.selectionStart, input.selectionEnd, 'end')
  input.dispatchEvent(new Event('input', { bubbles: true }))
}

/** Puts a text into the composer, for the player to complete and send. */
export function fillComposer(text: string) {
  const composer = document.querySelector<HTMLTextAreaElement>('textarea[data-composer]')
  if (!composer || composer.disabled) return
  composer.focus({ preventScroll: true })
  composer.select()
  replaceSelection(composer, text)
}
