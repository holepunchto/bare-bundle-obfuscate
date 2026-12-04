const binding = require('#binding')
const resolveOptions = require('./lib/options')
const { createError } = require('./lib/errors')

module.exports = function obfuscateModule(url, source, opts = {}) {
  const { flags, seed } = resolveOptions(opts)

  const { type = null } = opts

  url = typeof url === 'string' ? url : url.href

  const input = typeof source === 'string' ? Buffer.from(source) : source

  const result = binding.obfuscateModule(
    input.buffer,
    input.byteOffset,
    input.byteLength,
    flags,
    seed,
    url,
    type === null ? '' : type
  )

  if (result.diagnostics) throw createError(result.diagnostics, () => input)

  return {
    source: Buffer.from(result.buffer),
    extension: extensionOf(url)
  }
}

function extensionOf(url) {
  const end = url.search(/[?#]/)

  const match = (end === -1 ? url : url.slice(0, end)).match(/\.[a-z]+$/)

  return match === null ? '' : match[0]
}
