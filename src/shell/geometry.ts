let scaled: boolean | null = null

// Chromium returns rectangles after CSS zoom, older WebKit before it.
function rectsIncludeZoom() {
  if (scaled !== null) return scaled
  const probe = document.createElement('div')
  probe.style.cssText = 'position:absolute;visibility:hidden;width:100px;height:1px;zoom:2'
  document.body.append(probe)
  scaled = probe.getBoundingClientRect().width > 150
  probe.remove()
  return scaled
}

export const chatElement = () => document.getElementById('chat-root')

export function chatZoom(): number {
  const chat = chatElement()
  return (chat && Number(getComputedStyle(chat).zoom)) || 1
}

/** Window pixels, whether or not the element is inside a zoomed area. */
export function visualRect(element: Element, zoom = chatZoom()) {
  const { left, top, width, height } = element.getBoundingClientRect()
  const zoomed = chatElement()?.contains(element) || element.closest('[data-zoomed]')
  const factor = zoomed && !rectsIncludeZoom() ? zoom : 1
  return {
    left: left * factor, top: top * factor, width: width * factor, height: height * factor,
    right: (left + width) * factor, bottom: (top + height) * factor,
  }
}

export const isEditable = (element: Element | null) =>
  element instanceof HTMLElement && (element.isContentEditable || element.matches('input, textarea, select'))
