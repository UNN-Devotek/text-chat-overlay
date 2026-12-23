import { useProjection } from '../ipc/store'

export function App() {
  const phase = useProjection(({ state }) => state.session.phase)
  return <main>Text Chat Overlay: {phase}</main>
}
