const Bundle = require('bare-bundle')
const binding = require('#binding')
const resolveOptions = require('./lib/options')
const { createError } = require('./lib/errors')

module.exports = function obfuscate(bundle, opts = {}) {
  const { flags, seed } = resolveOptions(opts)

  if (!Bundle.isBundle(bundle)) bundle = Bundle.from(bundle)

  const input = bundle.toBuffer()

  const result = binding.obfuscate(input.buffer, input.byteOffset, input.byteLength, flags, seed)

  if (result.diagnostics) {
    throw createError(result.diagnostics, (url) => bundle.read(url))
  }

  return Bundle.from(Buffer.from(result.buffer))
}
