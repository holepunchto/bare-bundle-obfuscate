const Bundle = require('bare-bundle')
const binding = require('#binding')

const levels = {
  low: {
    strings: false,
    properties: false,
    rename: true,
    controlFlow: false,
    deadCode: false
  },
  medium: {
    strings: true,
    properties: true,
    rename: true,
    controlFlow: false,
    deadCode: false
  },
  high: {
    strings: true,
    properties: true,
    rename: true,
    controlFlow: true,
    deadCode: true
  }
}

module.exports = function obfuscate(bundle, opts = {}) {
  const { level = 'medium', seed = 0 } = opts

  if (!Object.hasOwn(levels, level)) throw new TypeError(`Unknown level '${level}'`)

  const defaults = levels[level]

  const {
    strings = defaults.strings,
    properties = defaults.properties,
    rename = defaults.rename,
    controlFlow = defaults.controlFlow,
    deadCode = defaults.deadCode,
    whitespace = true,
    comments = true
  } = opts

  if (!Number.isInteger(seed) || seed < 0 || seed > 0xffffffff) {
    throw new TypeError('Seed must be an integer between 0 and 2^32 - 1')
  }

  if (!Bundle.isBundle(bundle)) bundle = Bundle.from(bundle)

  let flags = 0

  if (strings) flags |= binding.STRINGS
  if (properties) flags |= binding.PROPERTIES
  if (rename) flags |= binding.RENAME
  if (controlFlow) flags |= binding.CONTROL_FLOW
  if (deadCode) flags |= binding.DEAD_CODE
  if (whitespace) flags |= binding.WHITESPACE
  if (comments) flags |= binding.COMMENTS

  const input = bundle.toBuffer()

  const result = binding.obfuscate(input.buffer, input.byteOffset, input.byteLength, flags, seed)

  if (result.diagnostics) throw createError(bundle, result.diagnostics)

  return Bundle.from(Buffer.from(result.buffer))
}

function createError(bundle, diagnostics) {
  const [first] = diagnostics

  let message = first.message

  if (first.url) {
    const { line, column } = position(bundle.read(first.url), first.start)

    message += ` at ${first.url}:${line}:${column}`
  }

  if (diagnostics.length > 1) message += ` (and ${diagnostics.length - 1} more)`

  const err = new SyntaxError(message)
  err.diagnostics = diagnostics
  return err
}

function position(source, offset) {
  let line = 1
  let column = 1

  for (let i = 0; i < offset && i < source.byteLength; i++) {
    if (source[i] === 0x0a) {
      line++
      column = 1
    } else {
      column++
    }
  }

  return { line, column }
}
