import { expect, test } from 'vitest'
import type { Backend } from '../ipc/backend'
import { state } from '../ipc/fixtures'
import { createStore } from '../ipc/store'
import type { Draft, Submission, Update, View } from '../ipc/types'
import { createDrafts } from './drafts'

const view: View = { kind: 'channel', id: 1 }
const draft = (text: string): Draft =>
  ({ view, text, route: { kind: 'message', channel: 1, peer: null }, used: text.length, limit: 300 })

async function setup() {
  const sent: string[] = []
  const waiting: (() => void)[] = []
  let outcome: () => Submission = () => 'written'
  let emit: (update: Update) => void = () => {}
  const backend = {
    async call(command: string, input: { text: string }) {
      if (command === 'submit') return outcome()
      sent.push(input.text)
      await new Promise<void>(resolve => waiting.push(resolve))
      return draft(input.text)
    },
    async subscribe(listener: (update: Update) => void) {
      emit = listener
      emit({ accountGeneration: '1', kind: 'snapshot', state, rows: [], drafts: [] })
    },
  } as unknown as Backend
  const store = createStore(backend)
  await store.start()
  const drafts = createDrafts(store)
  drafts.observe()
  const settle = () => new Promise(resolve => setTimeout(resolve))
  return {
    drafts, sent, settle,
    answer: async () => { waiting.shift()?.(); await settle() },
    receive: (text: string) => emit({ accountGeneration: '1', kind: 'draft', value: draft(text) }),
    submitWith: (next: () => Submission) => { outcome = next },
    text: () => drafts.get(view)?.text,
  }
}

test('only the newest edit follows the edit in progress', async () => {
  const { drafts, sent, settle, answer } = await setup()
  for (const text of ['a', 'ab', 'abc']) drafts.edit(view, text)
  await settle()
  await answer()
  await answer()
  expect(sent).toEqual(['a', 'abc'])
  expect(drafts.get(view)?.route?.text).toBe('abc')
})

test('an update from Rust does not replace text that Rust has not seen', async () => {
  const { drafts, answer, settle, receive, text } = await setup()
  drafts.edit(view, 'typing')
  receive('older')
  expect(text()).toBe('typing')
  await settle()
  await answer()
  receive('restored')
  expect(text()).toBe('restored')
})

test('text typed during a submission stays, and a failure keeps everything', async () => {
  const { drafts, answer, settle, submitWith, text } = await setup()
  drafts.edit(view, 'hello')
  await settle()
  await answer()
  const first = drafts.submit(view)
  expect(await drafts.submit(view)).toBeNull()
  drafts.edit(view, 'hello next')
  await settle()
  await answer()
  expect((await first)?.result).toBe('written')
  expect(text()).toBe(' next')

  await answer()
  submitWith(() => { throw { code: 'offline', owner: null } })
  const second = expect(drafts.submit(view)).rejects.toMatchObject({ code: 'offline' })
  await settle()
  await answer()
  await second
  expect(text()).toBe(' next')
})
