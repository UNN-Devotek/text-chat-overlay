import { mixed, readable, type Palette } from './contrast'

/**
 * Colors each letter, because a gradient that shines through transparent text turns black on Linux.
 * `from` and `to` are the part of the gradient that the text covers.
 */
export function Letters({ text, stops, palette, from = 0, to = 1 }: {
  text: string, stops: readonly string[], palette: Palette, from?: number, to?: number
}) {
  const letters = [...text]
  return (
    <span className="letters">
      {letters.map((letter, index) => (
        <span key={index} style={{ color: readable(mixed(stops, from + (to - from) * (index + 0.5) / letters.length), palette) }}>
          {letter}
        </span>
      ))}
    </span>
  )
}
