import { expect, test } from 'vitest'
import { fromHsv, toHsv } from '../../../src/settings/hsv'

test.each(['#000000', '#FFFFFF', '#808080', '#FF0000', '#00FF00', '#0000FF', '#C8A840', '#1DAE85', '#D635D8', '#FF0001'])(
  '%s survives the way through the picker', color => expect(fromHsv(toHsv(color))).toBe(color))
