// Runs inside KWin after `overlayPid`, `overlayClass` and `scriptName` are defined.
(() => {
  const unload = () => callDBus(
    'org.kde.KWin', '/Scripting', 'org.kde.kwin.Scripting', 'unloadScript', scriptName,
  )
  if (typeof workspace.constrain !== 'function') {
    unload()
    return
  }

  const SEARCH_MS = 3000
  const constrained = new Set()
  let overlay = null

  const isShown = window => !window.minimized && !window.hidden

  function update(window) {
    if (!overlay || window === overlay) return
    const wanted = overlay.keepAbove && isShown(overlay)
      && window.fullScreen && isShown(window) && window.output === overlay.output
    if (wanted === constrained.has(window)) return
    if (wanted) {
      workspace.constrain(window, overlay)
      constrained.add(window)
    } else {
      workspace.unconstrain(window, overlay)
      constrained.delete(window)
    }
  }

  const updateAll = () => workspace.windowList().forEach(update)

  function adopt(window) {
    overlay = window
    window.keepAboveChanged.connect(updateAll)
    window.closed.connect(() => {
      constrained.forEach(below => workspace.unconstrain(below, window))
      constrained.clear()
      overlay = null
      unload()
    })
    updateAll()
  }

  function watch(window) {
    const changed = () => (window === overlay ? updateAll() : update(window))
    window.fullScreenChanged.connect(changed)
    window.outputChanged.connect(changed)
    window.minimizedChanged.connect(changed)
    window.hiddenChanged.connect(changed)
    window.closed.connect(() => constrained.delete(window))
    const isOverlay = window.managed && window.pid === overlayPid
      && String(window.resourceClass).toLowerCase() === overlayClass
    if (!overlay && isOverlay) adopt(window)
    else update(window)
  }

  workspace.windowAdded.connect(watch)
  workspace.windowList().forEach(watch)

  const search = new QTimer()
  search.singleShot = true
  search.timeout.connect(() => {
    if (!overlay) unload()
  })
  search.start(SEARCH_MS)
})()
