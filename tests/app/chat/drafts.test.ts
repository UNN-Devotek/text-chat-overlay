import { expect, test } from 'vitest'
import type { Backend } from '../../../src/ipc/backend'
import { state } from '../ipc/fixtures'
import { createStore } from '../../../src/ipc/store'
import type { Draft, Submission, Submit, Update, View } from '../../../src/ipc/types'
import { createDrafts } from '../../../src/chat/drafts'

const view: View = { kind: 'channel', id: 1 }
const draft = (text: string): Draft =>
  ({ view, text, route: { kind: 'message', channel: 1, peer: null }, used: text.length, limit: 300 })

async function setup() {
  const sent: string[] = []
  const waiting: (() => void)[] = []
  const submitted: Submit[] = []
  let answerWith: (text: string) => Draft = draft
  let outcome: () => Submission = () => 'written'
  let emit: (update: Update) => void = () => {}
  const backend = {
    async call(command: string, input: Submit) {
      if (command === 'submit') {
        submitted.push(input)
        return outcome()
      }
      sent.push(input.text)
      await new Promise<void>(resolve => waiting.push(resolve))
      return answerWith(input.text)
    },
    async subscribe(listener: (update: Update) => void) {
      emit = listener
      signIn('1')
    },
  } as unknown as Backend
  const signIn = (accountGeneration: string) =>
    emit({ accountGeneration, kind: 'snapshot', state, rows: [], drafts: [] })
  const store = createStore(backend)
  await store.start()
  const drafts = createDrafts(store)
  drafts.observe()
  const settle = () => new Promise(resolve => setTimeout(resolve))
  return {
    drafts, sent, submitted, settle, signIn,
    replyTo: (peer: string) => {
      answerWith = text => ({ ...draft(text), route: { kind: 'message', channel: 8, peer } })
    },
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
  expect(await first).toBe('written')
  expect(text()).toBe(' next')

  await answer()
  submitWith(() => { throw { code: 'offline', owner: null } })
  const second = expect(drafts.submit(view)).rejects.toMatchObject({ code: 'offline' })
  await settle()
  await answer()
  await second
  expect(text()).toBe(' next')
})

test('a text set aside for a command returns when the command is sent or cleared', async () => {
  const { drafts, answer, settle, text } = await setup()
  drafts.edit(view, 'half')
  await settle()
  await answer()
  drafts.setAside(view)
  drafts.edit(view, '/mute A ')
  drafts.setAside(view)
  drafts.edit(view, '')
  expect(text()).toBe('half')

  drafts.setAside(view)
  drafts.edit(view, '/ban A ')
  const sent = drafts.submit(view)
  for (let i = 0; i < 4; i++) { await settle(); await answer() }
  expect(await sent).toBe('written')
  expect(text()).toBe('half')
})

test('work of the previous account never reaches Rust as work of the next one', async () => {
  const { drafts, sent, submitted, settle, answer, signIn, text } = await setup()
  drafts.edit(view, 'old account')
  const queued = expect(drafts.submit(view)).rejects.toMatchObject({ code: 'stale' })
  await settle()
  signIn('2')
  await answer()
  await queued
  expect(sent).toEqual(['old account'])
  expect(submitted).toEqual([])
  expect(text()).toBeUndefined()
})

test('a submission reply leaves a draft that Rust already cleared and restored', async () => {
  const { drafts, answer, settle, receive, submitWith, text } = await setup()
  drafts.edit(view, 'hello')
  await settle()
  await answer()
  submitWith(() => {
    receive('')
    receive('hello')
    return 'written'
  })
  const sent = drafts.submit(view)
  await settle()
  await answer()
  expect(await sent).toBe('written')
  expect(text()).toBe('hello')
})

test('a reply goes only to the recipient that the composer showed', async () => {
  const { drafts, submitted, settle, answer, replyTo, text } = await setup()
  replyTo('Player B')
  drafts.edit(view, '/re hi')
  await settle()
  await answer()
  replyTo('Player C')
  const changed = expect(drafts.submit(view)).rejects.toMatchObject({ code: 'wrongTarget' })
  await settle()
  await answer()
  await changed
  expect(submitted).toEqual([])
  expect(text()).toBe('/re hi')

  const second = drafts.submit(view)
  await settle()
  await answer()
  expect(await second).toBe('written')
  expect(submitted).toMatchObject([{ route: { peer: 'Player C' } }])
})
