import data from './emoji.json'

type Emoji = [native: string, words: string]

export const CATEGORIES = data as { label: string, emojis: Emoji[] }[]
export const WORDS = new Map(CATEGORIES.flatMap(({ emojis }) => emojis))

const characters = new Intl.Segmenter()

export const emojisIn = (text: string) =>
  [...new Set([...characters.segment(text)].map(({ segment }) => segment).filter(part => WORDS.has(part)))]
