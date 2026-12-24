import { mount } from '../../src/shell/mount'
import { createFake } from '../../tests/app/fake/backend'
import { scenarios } from './scenarios'

/**
 * Parameters: `state` names a scenario, `rows` sets the history, `background` is any CSS background
 * and `scale` the font scale. `window.fake` controls the backend from the console.
 */
const parameters = new URLSearchParams(location.search)
const fake = createFake(Number(parameters.get('rows') ?? 120))
Object.assign(window, { fake })
document.documentElement.style.background = parameters.get('background') ?? ''
const scale = Number(parameters.get('scale'))
if (scale) {
  const sheet = new CSSStyleSheet()
  sheet.replaceSync(`#chat-root { zoom: ${scale} }`)
  document.adoptedStyleSheets.push(sheet)
}
mount(fake.backend)
requestAnimationFrame(() => scenarios[parameters.get('state') ?? '']?.(fake))
