import type { ChatSpan, Row } from '../../../src/ipc/types'

const text = (value: string): ChatSpan[] => [{ kind: 'text', value }]
const plain = { bold: false, italic: false, underline: false, color: null }
const quiet = {
  tag: null, tagColor: null, color: null, msgColor: null, peer: null, mention: false, keyword: false, playback: true,
}

/** Covers every kind of row. Repeated in this order. */
export const samples: Omit<Row, 'key' | 'timestamp'>[] = [
  { ...quiet, channel: 1, sender: 'Player B', tag: '[MOD]', tagColor: '#4A9FE0', spans: text('Anyone at Whitespring?') },
  { ...quiet, channel: 3, sender: 'Vault Trader', color: '#50C878', spans: text('Selling fused bulk plans, two caps each.') },
  { ...quiet, channel: 6, sender: 'Player C', spans: text('Radiation Rumble event on this server.') },
  {
    ...quiet, channel: 1, sender: 'Player D', tag: '¬', tagColor: '#ADFF2F', spans: [
      { kind: 'text', value: 'The map is here: ' },
      { kind: 'link', label: 'example.com/…', url: 'https://example.com/a/long/path?with=query' },
      { kind: 'break' }, { kind: 'text', value: 'and the second line has <b>literal</b> markup.' },
    ],
  },
  { ...quiet, channel: 5, sender: 'Clan Mate', tag: '[TCO]', tagColor: '#202020', spans: text('Meet at the camp in five minutes.') },
  {
    ...quiet, channel: 1, sender: 'Player E',
    spans: text('A long message that wraps over several lines of the feed, so that the body continues at the left edge '
      + 'of the row instead of the end of the name. Averyveryverylongwordwithoutanyspacesthatmustbreaksomewhereinsidetherow.'),
  },
  { ...quiet, channel: 2, sender: '', spans: text('Scheduled relay restart in ten minutes.') },
  { ...quiet, channel: 8, sender: 'Player B', peer: 'Player B', spans: text('Ready?') },
  { ...quiet, channel: 8, sender: 'Player A', peer: 'Player B', spans: text('Two minutes.') },
  { ...quiet, channel: 6, sender: 'Player C', mention: true, spans: text('@Player_A join us at the mine') },
  { ...quiet, channel: 2, sender: '', msgColor: '#FF6644', spans: text('This command does not exist.') },
  {
    ...quiet, channel: 1, sender: 'Player F', mention: true, spans: [
      { kind: 'text', value: 'plain ' }, { kind: 'text', value: 'bold', style: { ...plain, bold: true } },
      { kind: 'text', value: ' ' }, { kind: 'text', value: 'italic', style: { ...plain, italic: true } },
      { kind: 'text', value: ' ' }, { kind: 'text', value: 'underline', style: { ...plain, underline: true } },
      { kind: 'text', value: ' ' }, { kind: 'text', value: 'green', style: { ...plain, color: { rgb: '#50C878' } } },
      { kind: 'text', value: ' ' }, { kind: 'text', value: 'Player A', style: { ...plain, color: 'mention' } },
    ],
  },
]
