import { expect, test } from 'vitest'
import { inputs, results, updates } from './fixtures'

// Rust reads the same file. Run `vitest -u` after a contract change.
test('the shared fixture file matches the typed fixtures', async () => {
  const text = JSON.stringify({ inputs, results, updates }, null, 1) + '\n'
  await expect(text).toMatchFileSnapshot('../../tests/fixtures/ipc.json')
})
