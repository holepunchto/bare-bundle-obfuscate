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

module.exports = function resolveOptions(opts = {}) {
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

  let flags = 0

  if (strings) flags |= binding.STRINGS
  if (properties) flags |= binding.PROPERTIES
  if (rename) flags |= binding.RENAME
  if (controlFlow) flags |= binding.CONTROL_FLOW
  if (deadCode) flags |= binding.DEAD_CODE
  if (whitespace) flags |= binding.WHITESPACE
  if (comments) flags |= binding.COMMENTS

  return { flags, seed }
}
