// @vitest-environment jsdom
import { act } from '@testing-library/react'
import { expect, test } from 'vitest'
import { fakeBackend } from '../../dev/backend'
import { mount } from './mount'

test('the interface renders after the first snapshot', async () => {
  document.body.innerHTML = '<div id="root"></div>'
  await act(async () => mount(fakeBackend()))
  expect(document.body.textContent).toContain('connected')
})
